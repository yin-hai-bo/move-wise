# Bundled Pikafish rules prototype

Upstream: https://github.com/official-pikafish/Pikafish
Upstream base commit: 9a3bab4f
Modified source commit: 1ea02f7585996395447c5cd1720e26acceba0886
Modification date: 2026-12-05
Binary SHA-256: 5491981f71abf96bc36578555aa0809f813bd234ad058be6a7d5bb35adc79503
Source tree SHA-1: 9648e9832704612d034c1c24409b9b4924604838
License: GPL-3.0-or-later (see COPYING.txt and source headers).

Pikafish-source.zip contains the corresponding modified source and build instructions.
The executable and ZIP are prepared local artifacts, excluded from Git but included in the application resources.
Run `pnpm engine:prepare` from the MoveWise repository to prepare them from the sibling Pikafish checkout.
The MoveWise repository also records the change as a Git patch under third_party/pikafish/patches/.
The --rules entry point returns JSON for legal moves and history-based adjudication.
No search or rules algorithms have been modified. The normal UCI entry point remains available.
This integration invokes only --rules and does not bundle an NNUE network.
Built for Windows x64/SSE2 with WSL Ubuntu's MinGW-w64 GCC 10.3.0 (static linking).
See MOVEWISE_RULES.md and scripts/build-movewise.ps1 inside the source archive.
