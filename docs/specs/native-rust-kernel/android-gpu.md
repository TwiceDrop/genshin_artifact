Status: ready-for-human

# Android 四人联合搜索 GPU 后端

开发者决定暂缓，等待明确启动指令。当前 Android 调试包保留 CPU 搜索。

现有 `kuutar_gpu` 使用 Windows Direct3D 11，Android 的 Capacitor 插件只接受 CPU 请求。后续需单独验证手机支持的数值能力、真实硬件收益、候选得分与排序的准确性，以及进度、停止并保留结果和取消。对照入口见[原生 GPU 核对](baseline/gpu.md)。本项不恢复旧 WebGPU 或计算用 WASM。
