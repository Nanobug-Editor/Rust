# Nanobug Rust 插件

面向 Nanobug V2。Rust 插件编译为 `wasm32-unknown-unknown`，从 `Cargo.toml` 和当前文件识别项目，通过宿主的 Tree-sitter 进程取得语法结果。

## 安装

使用同级 `nanobug` 项目中的编辑器和插件运行时。将配套构建的 `Nanobug.exe` 和 `nanobug-plugin-runtime.exe` 放在同一目录运行。

从本目录运行 `cargo run --locked --manifest-path ../nanobug/Cargo.toml --example package_plugins -- rust`，生成含英文 `README` 和中文 `README_zh` 的安装包。

1. 在 Nanobug 里依次按 `Space`、`Shift+P`，按 `Z` 打开「本地 ZIP 安装」。
2. 在文件选择器中打开 `dist/nanobug-rust-plugin.zip`，确认读取当前文档和项目文件、编辑文本以及运行本机工具的权限。
3. 打开包含 `Cargo.toml` 的项目，或单独打开一个 `.rs` 文件。

## 使用

| 操作 | 行为 |
| --- | --- |
| 打开 Rust 文件 | 自动为关键字、类型、函数、字面量、注释和属性着色。 |
| `:plugin rust-project` | 在状态栏显示当前 crate、通过成员规则识别的工作区和配置的 Rust 工具链。独立文件会显示为独立 Rust 文件。 |
| `:outline` | 浏览当前文件中的函数、类型、模块等符号。选中后按 Enter 跳转。 |
| `:fold` | 在光标处折叠或展开多行代码块。折叠后行号旁显示 `▸`。 |
| `:complete` | 用 rust-analyzer 补全当前光标处的符号、字段和方法。没有可用的语言服务时可使用基础关键字和模板补全。 |
| 实时诊断和 `:diagnose` | 有诊断的行会带标记，光标位于诊断范围时可在底部看到消息。用 `:diagnose` 浏览并定位问题。语言服务不可用时仍可手动查看语法诊断。 |
| `:definition` 或普通模式 `gd` | 跳到光标处符号的定义。有多个目标时可从列表选择。同一文件内跳转后可用 `Ctrl+o` 返回。 |
| 普通模式 `K` | 在光标旁显示当前符号的签名、类型和文档注释，按 `Esc` 关闭。 |
| `:format` | 在普通模式下用 rustfmt 格式化当前 `.rs` 文件，包括尚未保存的修改。格式化作为一次撤销操作。 |

补全、诊断和大纲使用编辑器当前未保存的文本。语言功能沿用宿主的 120 KiB 文档快照上限。项目识别读取打开目录内的清单和工具链文件，处理工作区的 `members`、`exclude` 和指向祖先清单的 `package.workspace`。同一目录存在两种工具链文件时优先读取 `rust-toolchain`。 [Cargo 工作区](https://doc.rust-lang.org/cargo/reference/workspaces.html) · [rustup 工具链覆盖](https://rust-lang.github.io/rustup/overrides.html)

## rust-analyzer

在项目目录运行 `rustup component add rust-analyzer rust-src`，或把安装好的 rust-analyzer 放在编辑器可见的 PATH 中。在 Rust 插件的 **Modules** 页为当前项目选择 **Allow project execution**。打开 Cargo 工作区根目录可使用完整的项目索引。 [rust-analyzer 安装说明](https://rust-analyzer.github.io/book/rust_analyzer_binary.html)

三个模块共用 `detect.js`。打开 `.rs` 文件时，`document` 提供语法高亮、折叠和大纲，`format` 提供 Rust 格式化。独立 Rust 文件也会激活 `complete`，使用补全、诊断和定义跳转。发现项目根目录中的 `Cargo.toml` 时，`complete` 会请求预启动 rust-analyzer。项目已允许工具执行时，打开该项目即可开始索引。

当 `fuzz/Cargo.toml` 声明 cargo-fuzz 项目时，插件会自动排除生成崩溃样本的 `fuzz/artifacts`。项目的 `.nb/plugin-setting/rust.toml` 可追加手动排除目录。 [cargo-fuzz 项目标识](https://github.com/rust-fuzz/cargo-fuzz/blob/main/src/project.rs#L1069-L1086)

语言服务分析编辑器中尚未保存的 Rust 文本。补全支持单处文本替换。实时诊断来自 rust-analyzer 的原生分析，当前接入采用编辑时分析、关闭保存时执行 `cargo check` 的配置。

## Rust 格式化

在项目目录运行 `rustup component add rustfmt` 为该项目使用的工具链安装 rustfmt。在 Rust 插件的 **Modules** 页为当前项目选择 **Allow project execution**，然后在 Rust 文件中运行 `:format`。 [rustfmt 官方安装说明](https://github.com/rust-lang/rustfmt#quick-start)

保存时格式化默认关闭。打开项目中的 `.rs` 文件，进入 Rust 插件的 **Settings**，把 **Scope** 设为当前项目，切换 **Format .rs on save** 为 **On**，然后选 **Apply**。如果同时有多个格式化插件，可以用 **Use this formatter for .rs** 选定 Rust 插件。rustfmt 报错或超时时，编辑器会保存当前文本并在状态栏显示原因。

从 0.3.8 起，`src/project/formatter.rs` 通过 SDK 的 `Request::Formatter` 读取项目内的 `Cargo.toml`。插件从目标文件所在目录向上查找包声明。`package.edition` 省略时使用 2015，`edition.workspace = true` 时按 `package.workspace` 指向的目录或最近的工作区读取 `workspace.package.edition`。找不到包时沿用 rustfmt 默认参数。插件只选择清单列出的 2015、2018、2021、2024，非法值、缺少继承来源和越界路径都会使本次格式化失败。

启用保存时格式化后用 `Ctrl+S`。Vim 的 `:w 文件名` 保留写副本语义。已有 0.3.7 安装包通过宿主内置的适配器快照使用同一套解析逻辑。更新快照时在本仓库运行 `cargo build --offline --locked --target wasm32-unknown-unknown --release`，将产物 `nanobug_rust_plugin.wasm` 同步至同级编辑器仓库的 `plugins/languages/adapters/rust.wasm` 并重新构建运行时。

## 构建

同级 `nanobug/plugins/sdk` 提供 Rust SDK。在插件目录运行以下 PowerShell 命令。

```powershell
rustup target add wasm32-unknown-unknown
cargo test --locked
.\Build.ps1
```

生成的 ZIP 位于 `dist/nanobug-rust-plugin.zip`。
