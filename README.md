# Paru-lscache (人工智能翻译，不保证准确)
功能丰富的 AUR 助手

[![paru](https://img.shields.io/aur/version/paru?color=1793d1&label=paru&logo=arch-linux&style=for-the-badge)](https://aur.archlinux.org/packages/paru/) [![paru-bin](https://img.shields.io/aur/version/paru-bin?color=1793d1&label=paru-bin&logo=arch-linux&style=for-the-badge)](https://aur.archlinux.org/packages/paru-bin/) [![paru-git](https://img.shields.io/aur/version/paru-git?color=1793d1&label=paru-git&logo=arch-linux&style=for-the-badge)](https://aur.archlinux.org/packages/paru-git/)

> **注意：此版本非官方版本。此版本加入了 `packages-meta-v1.json` 的缓存，搜索包更快，不保证稳定，不保证快速跟随官方更新。**

## 描述

Paru 是你标准的 pacman 封装 AUR 助手，拥有大量功能且交互极少。

[![asciicast](https://asciinema.org/a/sEh1ZpZZUgXUsgqKxuDdhpdEE.svg)](https://asciinema.org/a/sEh1ZpZZUgXUsgqKxuDdhpdEE)

## 安装

```sh
sudo pacman -S --needed base-devel
git clone https://aur.archlinux.org/paru.git
cd paru
makepkg -si
```

## 贡献

参见 [CONTRIBUTING.md](./CONTRIBUTING.md)。

## 通用技巧

- **手册页**：关于 paru 选项和配置文件的文档，请分别参阅 `paru(8)` 和 `paru.conf(5)`。
- **颜色**：Paru 仅在 pacman 中启用颜色时才启用颜色。在你的 `pacman.conf` 中启用 `color`。
- **基于文件的审查**：要获得更高级的审查流程，请在 `paru.conf` 中启用 `FileManager` 并选择你喜欢的文件管理器。
- **翻转搜索顺序**：要让搜索结果从底部开始向上排列，请在 `paru.conf` 中启用 `BottomUp`。
- **编辑 PKGBUILD**：编辑 PKGBUILD 时，你可以提交更改使其永久生效。当软件包升级时，`git` 会尝试将你的更改与上游的更改合并。
- **PKGBUILD 语法高亮**：你可以安装 [`bat`](https://github.com/sharkdp/bat) 以在 PKGBUILD 审查期间启用语法高亮。
- **跟踪 -git 软件包**：Paru 通过监控上游仓库来跟踪 -git 软件包。Paru 只能对由 paru 本身安装的软件包执行此操作。`paru --gendb` 将使 paru 感知到并非由它安装的软件包。

## CachePackageMeta —— 离线搜索缓存

`CachePackageMeta` 让 `paru -Ss` 不再实时请求 AUR RPC，而是读取本地缓存的 `packages-meta-v1.json`（AUR 官方全量包元数据，非 ext 版）。开启后断网也能搜，搜索耗时从数秒级（受网络 RTT 影响）降到亚秒级。

> 依赖解析、安装、`-Si` 等仍走 RPC，本功能只接管搜索，不影响其它流程。

### 工作原理

- `paru --fetch-meta` 手动下载 `packages-meta-v1.json.gz` → 解压 → 落盘到 `cache_dir`，同时生成一份行式索引 `packages-meta-v1.tsv` 供搜索快速扫描。
- 开启 `CachePackageMeta` 后，`paru -Ss` 只扫本地索引，不发网络请求。
- **不会自动拉取**：缓存过期或缺失时需手动重跑 `paru --fetch-meta`。

### 开启步骤

1. 在 `paru.conf` 的 `[options]` 段加入：

   ```ini
   [options]
   CachePackageMeta
   # 可选：缓存最大存活时长，超期搜索会提示重新拉取。
   # 支持单位 s/m/h/d/w，裸数字按天计。不设则永不过期。
   CachePackageMetaMaxAge = 1d
   ```

2. 手动拉取一次元数据：

   ```sh
   paru --fetch-meta
   ```

3. 之后即可离线搜索：

   ```sh
   paru -Ss firefox
   ```

### 配置项

| 选项 | 说明 |
| --- | --- |
| `CachePackageMeta` | 开启离线搜索（布尔开关，支持 `= yes`） |
| `CachePackageMetaMaxAge` | 缓存最大存活时长，超期提示重拉；不设则不过期 |

### 命令

| 命令 | 说明 |
| --- | --- |
| `paru --fetch-meta` | 手动下载并解压 package-meta，刷新本地缓存与索引 |

### 注意事项

- **匹配语义**：离线搜索复刻了线上 `name-desc` / `name` 的小写子串匹配，多 target 需全部命中，行为与在线一致。
- **无依赖信息**：v1 元数据不含依赖字段，故离线搜索只用于查包；依赖解析仍走 RPC。
- **正则搜索不受影响**：`-Ssx` 仍走原 `packages.gz` 实时路径。
- **缓存位置**：默认在 `$XDG_CACHE_HOME/paru`（否则 `~/.cache/paru`）下，文件为 `packages-meta-v1.json` 与 `packages-meta-v1.tsv`。

## 示例

- `paru <target>` -- 交互式搜索并安装 `<target>`。
- `paru` -- `paru -Syu` 的别名。
- `paru -S <target>` -- 安装指定的软件包。
- `paru -Sua` -- 升级 AUR 软件包。
- `paru -Qua` -- 打印可用的 AUR 更新。
- `paru -G <target>` -- 下载 `<target>` 的 PKGBUILD 及相关文件。
- `paru -Gp <target>` -- 打印 `<target>` 的 PKGBUILD。
- `paru -Gc <target>` -- 打印 `<target>` 的 AUR 评论。
- `paru --gendb` -- 生成用于跟踪 `*-git` 软件包的开发数据库。这仅在你初次开始使用 paru 时需要。
- `paru -Bi .` -- 构建并安装当前目录中的 PKGBUILD。

## IRC

Paru 现在有 IRC 频道了。在 [Libera Chat](https://libera.chat/) 上的 #paru。欢迎加入讨论和获取 paru 相关帮助。

## 调试

Paru 不是官方工具。如果 paru 无法构建某个软件包，你应首先检查 makepkg 是否能成功构建该软件包。如果 makepkg 无法构建，那么你应将问题报告给该软件包的维护者。否则，这很可能是 paru 的问题，应在此处报告。
