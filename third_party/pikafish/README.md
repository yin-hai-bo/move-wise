# Pikafish 修改记录

- 上游：https://github.com/official-pikafish/Pikafish
- 上游基线：`9a3bab4f8a8a26b9ed6975ac9b8a563156059e1c`
- 修改版提交：`1ea02f7585996395447c5cd1720e26acceba0886`
- 补丁：`patches/0001-add-standalone-json-rules-service.patch`
- 许可证：GPL-3.0-or-later。

补丁由 `git format-patch` 导出，保留提交说明和作者信息，无需取得官方仓库推送权限。

## 恢复修改版

在一个新的工作目录中执行，`<MoveWise>` 替换为本仓库的绝对路径：

```powershell
git clone https://github.com/official-pikafish/Pikafish.git Pikafish-movewise
git -C Pikafish-movewise checkout -b movewise-rules 9a3bab4f8a8a26b9ed6975ac9b8a563156059e1c
git -C Pikafish-movewise am "<MoveWise>/third_party/pikafish/patches/0001-add-standalone-json-rules-service.patch"
```

`git am` 会保留补丁中的作者信息，但提交时间等元数据可能不同，因此恢复后的提交编号不一定等于原编号。补丁已验证：应用到上游基线后，全部文件内容与原修改版提交完全一致。

构建与测试说明见恢复后的 `MOVEWISE_RULES.md` 和 `scripts/build-movewise.ps1`。

## 补丁与完整源码的用途

补丁用于版本控制和审查，只保存我们对上游的修改，不能单独恢复未包含在补丁中的上游文件。

当前 MoveWise 同时分发皮卡鱼二进制文件，因此仍在本地准备 `src-tauri/resources/pikafish/Pikafish-source.zip`，作为随包提供的完整对应源码。EXE 和 ZIP 都不由 Git 跟踪；补丁不直接替代完整源码的分发安排。

如果以后改为在发布页面提供完整对应源码下载，可另行移除随包 ZIP；届时须更新源码获取说明，并确保对应源码持续可获得。详见根目录 `THIRD_PARTY_NOTICES.md`。

## 本地产物管理

资源目录固定为 `src-tauri/resources/pikafish/`：

- `pikafish.exe`、`Pikafish-source.zip`、`pikafish.nnue`：本地准备、Git 忽略，运行和打包时使用。
- `COPYING.txt`、`SOURCE.md`、`NNUE-LICENSE.md`：由 Git 管理。
- 本目录的补丁、`engine.json` 和项目的准备脚本：由 Git 管理。

默认从固定的 GitHub Release 下载 EXE 和完整源码 ZIP，并按照 `engine.json` 校验两者的 SHA-256。匹配的本地文件直接复用，无需网络：

```powershell
pnpm engine:prepare
```

开发引擎时，可显式指定本地仓库，EXE 和源码 ZIP 从该仓库准备：

```powershell
pnpm engine:prepare -EngineRepository "D:\src\Pikafish"
```

本地模式不修改源仓库。它检查源码树版本、已跟踪文件是否干净及 EXE 的 SHA-256，再复制程序并从该源码提交生成 ZIP。源码树相同即可，允许 `git am` 后提交编号变化。ZIP 元数据可能随提交变化，本地模式不要求 ZIP 的字节校验值与 Release 附件相同。

两种模式都会下载或复用清单中 SHA-256 锁定的官方 NNUE 权重。权重单独许可，当前仅按非商业开发用途接入，详情见资源目录的 `NNUE-LICENSE.md`。

脚本不自动安装工具或重新编译。尚未构建时，按前述恢复步骤取得源码，在引擎仓库运行 `scripts/build-movewise.ps1`，然后准备资源。编译器版本、构建时间或选项可能影响 EXE 校验值；新构建须经验证后同步更新 `engine.json` 和 `SOURCE.md`，脚本不会自动接受不匹配的二进制文件。

新克隆的 MoveWise 必须先准备引擎，才能运行 `pnpm tauri dev` 或构建桌面程序；缺少产物时 Rust 构建会给出提示。

## 发布产物存放

当前产物位于 [pikafish-rules-v1](https://github.com/yin-hai-bo/move-wise/releases/tag/pikafish-rules-v1)。准备脚本使用 `engine.json` 中固定的 Release 下载地址和两个 SHA-256，不跟随 latest。详细的首次运行、离线使用、版本升级和故障排查见根目录 [README.md](../../README.md)。

升级引擎时更新源码基线、补丁及校验记录。安装包仍从本地资源目录取文件，无需改动运行时代码。

取消跟踪不等于清除旧 Git 历史：已有提交中的 EXE 和 ZIP 仍存在，本次不重写历史。
