# Myrror 桌面端

桌面端使用 Tauri 2 和 SvelteKit / TypeScript。当前页面包含官方模板的问候示例，可以用来验证前端调用 Rust。

在 `apps/desktop` 下执行：

```sh
npm ci
npm run tauri dev
```

`npm run check` 检查前端类型，`npm run build` 将静态页面构建到 `build/`。Windows 开发需要 Rust MSVC 工具链、Visual Studio C++ 构建工具和 WebView2。 [Tauri 环境要求](https://v2.tauri.app/start/prerequisites/)
