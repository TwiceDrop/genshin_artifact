use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::Mutex,
};
use tauri::{AppHandle, Manager, PhysicalSize, RunEvent, WindowEvent};

const FILE: &str = "window-size.json";

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub(super) struct WindowSize {
    pub width: f64,
    pub height: f64,
    pub maximized: bool,
}

impl WindowSize {
    pub fn load(data: &Path) -> Self {
        let saved = fs::read(data.join(FILE))
            .and_then(|bytes| serde_json::from_slice(&bytes).map_err(io::Error::from));
        match saved {
            Ok(size) => size,
            Err(error) => {
                if error.kind() != io::ErrorKind::NotFound {
                    super::log(
                        &data.join("window.log"),
                        &format!("读取窗口大小失败：{error}"),
                    );
                }
                Self {
                    width: 1440.0,
                    height: 960.0,
                    maximized: false,
                }
            }
        }
    }

    fn resize(&mut self, size: PhysicalSize<u32>, scale: f64, maximized: bool) {
        // Minimizing sends a zero client area. Maximizing must preserve the restore size.
        if size.width == 0 || size.height == 0 {
            return;
        }
        self.maximized = maximized;
        if !maximized {
            let logical = size.to_logical::<f64>(scale);
            self.width = logical.width;
            self.height = logical.height;
        }
    }

    fn save(&self, data: &Path) -> io::Result<()> {
        let tmp = data.join("window-size.tmp");
        fs::write(&tmp, serde_json::to_vec(self)?)?;
        fs::rename(tmp, data.join(FILE))
    }
}

pub(super) struct WindowMemory {
    data: PathBuf,
    size: Mutex<WindowSize>,
}

impl WindowMemory {
    pub fn new(data: PathBuf, size: WindowSize) -> Self {
        Self {
            data,
            size: Mutex::new(size),
        }
    }

    pub fn handle(&self, app: &AppHandle, event: &RunEvent) {
        match event {
            RunEvent::WindowEvent {
                label,
                event: WindowEvent::Resized(size),
                ..
            } if label == "main" => {
                let Some(window) = app.get_webview_window(label) else {
                    return;
                };
                let capture = || -> tauri::Result<()> {
                    if !window.is_minimized()? {
                        self.size.lock().unwrap().resize(
                            *size,
                            window.scale_factor()?,
                            window.is_maximized()?,
                        );
                    }
                    Ok(())
                };
                if let Err(error) = capture() {
                    super::log(
                        &self.data.join("window.log"),
                        &format!("获取窗口大小失败：{error}"),
                    );
                }
            }
            // The main window may already be destroyed when the process exits.
            RunEvent::Exit => {
                if let Err(error) = self.size.lock().unwrap().save(&self.data) {
                    super::log(
                        &self.data.join("window.log"),
                        &format!("保存窗口大小失败：{error}"),
                    );
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reopen_preserves_normal_size_across_dpi_maximize_and_minimize() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../.cache/test/window-size")
            .join(std::process::id().to_string());
        fs::create_dir_all(&path).unwrap();
        let mut size = WindowSize::load(&path);
        assert_eq!(
            (size.width, size.height, size.maximized),
            (1440., 960., false)
        );
        size.resize(PhysicalSize::new(1800, 1200), 1.5, false);
        size.save(&path).unwrap();
        let mut size = WindowSize::load(&path);
        assert_eq!(
            (size.width, size.height, size.maximized),
            (1200., 800., false)
        );
        size.resize(PhysicalSize::new(1920, 1040), 1.0, true);
        size.resize(PhysicalSize::new(0, 0), 1.0, false);
        size.save(&path).unwrap();
        let mut size = WindowSize::load(&path);
        assert_eq!(
            (size.width, size.height, size.maximized),
            (1200., 800., true)
        );
        size.resize(PhysicalSize::new(1100, 750), 1.0, false);
        size.save(&path).unwrap();
        assert_eq!(
            WindowSize::load(&path),
            WindowSize {
                width: 1100.,
                height: 750.,
                maximized: false
            }
        );
        fs::remove_file(path.join(FILE)).unwrap();
        fs::remove_dir(path).unwrap();
    }
}
