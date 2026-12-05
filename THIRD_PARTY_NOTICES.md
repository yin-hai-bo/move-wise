# 第三方许可说明

MoveWise 自有代码采用根目录 `LICENSE` 中的 MIT 许可证。该许可证不替代以下第三方软件的许可证。

## Pikafish

- 上游项目：https://github.com/official-pikafish/Pikafish
- 许可证：GPL-3.0-or-later，保留上游版权声明。
- 本项目使用经过修改的 Windows x64 可执行程序，通过独立进程及标准输入输出通信，不进行 DLL 或静态链接。
- 修改内容：增加 `--rules` 模式，使用现有棋规返回合法着法、局面与历史裁决结果；未修改搜索或棋规算法。
- 修改日期：2026-12-05。
- Git 补丁及恢复方法位于 `third_party/pikafish/`，用于版本记录；补丁不替代下述完整对应源码。
- 对应源码、构建方法及回归测试随程序提供，位于 `src-tauri/resources/pikafish/Pikafish-source.zip`；安装后的资源目录中为 `pikafish/Pikafish-source.zip`。
- EXE 和源码 ZIP 是被 Git 忽略的本地产物，运行 `pnpm engine:prepare` 准备；它们仍会随安装包分发。准备及版本校验方法见 `third_party/pikafish/README.md`。
- 完整许可证位于同目录的 `COPYING.txt`，准确源码版本及程序校验值记录在 `SOURCE.md`。
- 当前集成仅使用规则模式，不随包提供 NNUE 权重。后续加入权重或其他数据时需单独记录其来源与许可。

发布包含 Pikafish 的程序时，应一并保留对应许可证、版权与修改说明，以及能够生成所分发版本的对应源码和构建说明。

本文件说明当前采用的许可范围和分发安排，不将第三方代码重新许可为 MIT。
