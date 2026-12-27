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
- 当前集成使用 `--rules` 进行规则裁决，并通过原有 UCI 接口搜索应手；两个入口均由独立进程提供。

## Pikafish NNUE 权重

- 来源：https://github.com/official-pikafish/Networks ，文件名 `pikafish.nnue`。
- 权重使用独立的 NNUE-License，要求合法使用，未经授权不得商用；并非 MIT 或引擎的 GPL 授权范围。
- 当前按非商业开发用途接入并随包分发；商用前需另行取得官方授权。
- 权重许可原文、来源地址、核对日期和 SHA-256 位于 `src-tauri/resources/pikafish/NNUE-LICENSE.md`，随程序保留。
- 权重由准备脚本下载并校验，不由 Git 跟踪。准确下载地址和 SHA-256 记录在 `third_party/pikafish/engine.json`。

发布包含 Pikafish 的程序时，应一并保留对应许可证、版权与修改说明，以及能够生成所分发版本的对应源码和构建说明。

本文件说明当前采用的许可范围和分发安排，不将第三方代码重新许可为 MIT。

## 《梅花谱》古谱数据

- 来源：[engineXQ 古谱数据](https://github.com/kitsook/engineXQ/blob/4c4cd74d5dff720476c57289fc97eebad34199be/public/library/classical/meihuapu.json)，版本 `4c4cd74d5dff720476c57289fc97eebad34199be`。
- 历史作品：清代王再越《梅花谱》，上游将历史着法列为公共领域，并剥离了现代评注。[上游数据许可说明](https://github.com/kitsook/engineXQ/blob/4c4cd74d5dff720476c57289fc97eebad34199be/THIRD_PARTY_LICENSES.md) 第 9 节。
- 上游原始 XQF 档案来自 [象棋鱼](https://github.com/zfdang/chinese-chess-fish-android)，MIT，Copyright (c) 2024 Zhengfa Dang。
- 本项目从上游 JSON 中选出原书的 31 局，按六章整理并保留全部着法与变着，存放于 `src/data/meihuapu.json`。
- engineXQ 采用 MIT 许可证，Copyright (c) 2026 engineXQ Contributors。许可全文见 `third_party/enginexq/LICENSE.txt`。
- XQF 导入器参考 engineXQ 的 [XQF 格式解析器](https://github.com/kitsook/engineXQ/blob/4c4cd74d5dff720476c57289fc97eebad34199be/scripts/lib/xqfParser.ts)，并保留原始评注和变着。导入的用户棋书保存在本地。
