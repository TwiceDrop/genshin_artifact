export function shouldShowWebVersionNotice({native, tauri, localProgram, development, port}) {
    return !native && !tauri && !localProgram && (!development || port === '8082')
}
