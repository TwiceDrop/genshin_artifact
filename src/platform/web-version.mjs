export function shouldShowWebVersionNotice({native, tauri, localProgram, development}) {
    return !development && !native && !tauri && !localProgram
}
