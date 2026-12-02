# Myrror 桌面端布局与交互约定

本文记录当前 `apps/desktop` 里已经落地的布局逻辑，以源码为准。`docs/superpowers/plans/2026-12-02-desktop-ui-refactor.md` 是此前的改造提案；它与本文冲突时，以本文和当前代码为准。

## 一、页面骨架

`src/routes/+page.svelte` 只负责状态与后端调用，界面固定在 `100vh` 的两列结构中：

- `.app-shell`：横向 flex，高度 `100vh`。
- `Sidebar`：左侧资料栏，宽度可变，最多占视口一半。
- `main`：占据侧栏之外的全部空间，自身 `padding: 24px`，纵向 flex，内部间距 `16px`。

`main` 不设 `max-width`，也不整体居中。页面内容宽度限制只加在内部元素上，因此滚动区域可以一直延伸到窗口右边缘。

## 二、侧边栏

组件：`src/lib/components/Sidebar.svelte`。

### 尺寸与折叠

- 展开时默认宽度 `248px`，可用鼠标拖动右侧把手，或用方向键左右调整，每次 `16px`。
- 最小宽度 `200px`，最大宽度 `Math.floor(window.innerWidth / 2)`，并受 CSS `max-width: 50vw` 约束。
- 折叠后变成 `52px` 的竖条，只保留展开按钮和竖排“资料库”标签。
- 拖拽期间给 `body` 加 `resizing` 类：全局 `cursor: col-resize`、`user-select: none`，同时关闭侧栏的 `width` 过渡，避免拖拽追赶动画。

### 分组列表

当前只有占位分组：人物档案、日记、随笔、收藏片段。明确标注“界面占位，尚未接入数据”，不写真实数据，也不调用接口。

- 每个分组是一个 `.library-section`，标题按钮用 `aria-expanded` 表达展开状态。
- 全部收起时，四个标题按自然高度堆在侧栏顶部。
- 展开一个分组时，该分组占满剩余空间；再次点击同一标题会收起。
- 列表内容用 `.library-list-wrap` 包住，内部 `.library-list` 设置 `flex: 1`，这样展开后的暖黄背景能真正填满可用高度。

### 展开动画

动画由 Svelte 5 的 `Tween` 驱动，而不是 CSS `transition: flex-grow`：

```ts
const sectionGrowth = new Tween(
  librarySections.map(() => 0),
  { duration: 220, easing: cubicOut },
);
```

`toggleSection` 调用 `sectionGrowth.set(...)`，模板用 `style:flex-grow={sectionGrowth.current[index]}` 读取插值结果。宽度/透明度也由同一个当前值派生，保证收起和展开方向一致。

## 三、对话区与滚动条

组件：`src/lib/components/ChatThread.svelte`。

### 滚动条位置

滚动容器是 `.thread`，它必须占据侧栏之外的整个区域：

```css
.thread {
  flex: 1;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  margin-right: -24px;
  padding: 4px 24px 12px 0;
}
```

`main` 有 `padding: 24px`，`.thread` 用 `margin-right: -24px` 抵消右侧内边距，再用 `padding-right: 24px` 把内容推回原位置。结果是内容仍与页面右侧保持 24px 间距，但滚动条贴在窗口最右边，而不是局限在某个居中块里。

### 内容宽度

宽度限制加在 `.thread` 内部的 `.thread-content`，不加在滚动容器本身：

- `.thread-content`：`width: 100%; max-width: 860px; margin-inline: auto;`
- 聊天气泡：总宽 `max-width: min(720px, calc(100% - 48px))`，并设 `box-sizing: border-box`。
- 工具确认卡片：`max-width: min(640px, calc(100% - 48px))`，同样计入边框。

这样窗口足够宽时内容不会无限拉伸；窗口变窄时内容随可用空间收缩，两侧仍保留间距，而滚动条始终在最右侧。

### 消息呈现

- 助手消息经 `marked.parse` 解析后用 `DOMPurify.sanitize` 净化，再通过 `{@html}` 渲染。
- 用户消息保留气泡和 `white-space: pre-wrap`。
- 空会话时显示一段引导文字。
- 工具确认区作为一张独立卡片放在消息流中，包含批次内的待确认项和“拒绝 / 批准”按钮。

## 四、输入区与发送按钮

组件：`src/lib/components/Composer.svelte`。

- 输入框在 `.composer` 框内，`resize: none`，不提供手动拖拽把手。
- `$effect` 先把 `height` 设为 `auto`，再按 `scrollHeight + 上下边框` 设置高度，上限 `MAX_INPUT_HEIGHT = 160px`。
- 未超过阈值时 `overflow-y: hidden`，超过阈值后改为 `auto`，由输入框自己滚动。
- `meta` 信息与“发送”按钮放在输入框下方同一行，按钮属于 `.composer` 框的一部分，而不是浮动在外部。
- 非桌面端、忙、存在待确认或输入为空时按钮禁用。

## 五、配色

整体按暖色系，绿色只用于主要操作和自己的消息气泡，不用于资料列表的展开背景。

| 用途 | 色值 | 说明 |
| --- | --- | --- |
| 页面背景 | `#f5f4f1` | 暖灰白 |
| 侧边栏背景 | `#eeece6` | 比页面略深 |
| 分区标题悬停 | `#e4e1da` | 侧栏同色系 |
| 普通边框 | `#d9d5cc` / `#e0ddd6` / `#d7d3ca` | 暖灰棕 |
| 工具确认卡片 | `#fdf7e6`，边框 `#e6d5a8` | 暖黄，与侧栏同色系 |
| 展开的资料列表 | `#f7edd6`，边框 `#dfc993` | 暖黄，比侧栏明显但仍同色系 |
| 主要按钮 | `#3f6b52` | 低饱和绿 |
| 用户气泡 | `#eaf1ec`，边框 `#d5dfd8` | 浅绿 |

展开列表的背景和边框使用 `180ms` 过渡；高度与展开比例使用 `Tween`，两者职责不同，不要互换。

## 六、非桌面端降级

`hasTauriBridge()` 检查 `window.__TAURI_INTERNALS__`。浏览器中打开页面时：

- 不调用任何 Tauri 命令；
- 显示“请在桌面端使用”；
- 输入框和发送按钮禁用；
- 不抛出 `invoke` 未定义的异常。

## 七、组件边界

| 文件 | 职责 |
| --- | --- |
| `src/routes/+page.svelte` | 状态、Tauri 调用、失败恢复、组件组装 |
| `src/lib/types.ts` | 聊天消息、待确认、执行结果与状态类型 |
| `src/lib/components/Sidebar.svelte` | 侧栏尺寸、折叠、分组动画与占位列表 |
| `src/lib/components/ChatThread.svelte` | 消息列表、Markdown 渲染、工具确认卡片和滚动容器 |
| `src/lib/components/Composer.svelte` | 草稿、自动增高、发送按钮与禁用状态 |

组件之间只通过 props 和回调通信。新增布局规则时优先放进对应组件，避免在 `+page.svelte` 里重新堆积样式。

## 八、验证方式与限制

- `npm run check`：当前为 0 errors / 0 warnings。
- `npm run build`：构建成功，`src` 中不再使用已废弃的 `tweened`。
- 布局与展开终态在浏览器预览中核对：展开列表高度约 458px，背景 `rgb(247, 237, 214)`，边框 `rgb(223, 201, 147)`。
- WonWork 内置浏览器不触发 `requestAnimationFrame`，也不推进 CSS 过渡。验证动画时需要在页面里临时补帧调度，读取最终颜色时临时关闭过渡；这些只是验证手段，不属于产品代码。
- 真实 Tauri WebView 中的字体、焦点和动画仍需最终视觉确认。
