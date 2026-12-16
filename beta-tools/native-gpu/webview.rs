//! Entry point for the isolated WebView2 test build only.
mod native;

fn main() {
    let profile = std::env::var_os("WEBVIEW2_USER_DATA_FOLDER").unwrap();
    let url: tauri::Url = std::env::var("KUUTAR_PROBE_URL").unwrap().parse().unwrap();
    native::register(tauri::Builder::default())
        .setup(move |app| {
            let allowed = url.clone();
            let view = tauri::WebviewWindowBuilder::new(app, "main", tauri::WebviewUrl::External(url))
                .on_navigation(move |current| {
                    let mut page = current.clone();
                    page.set_fragment(None);
                    page == allowed
                })
                .visible(false)
                .data_directory(profile.into())
                .incognito(true);
            let view = if std::env::var_os("KUUTAR_PROBE_PAGE").is_some() {
                view.inner_size(1440., 920.)
            } else {
                view
            };
            let view = view.build()?;
            std::thread::spawn(move || {
                let _ = std::io::stdin().read_line(&mut String::new());
                view.close().expect("close probe window");
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("WebView2 probe failed");
}
