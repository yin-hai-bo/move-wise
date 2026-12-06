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
Run `pnpm engine:prepare` from the MoveWise repository to download and verify the pinned release assets.
Release: https://github.com/yin-hai-bo/move-wise/releases/tag/pikafish-rules-v1
Source ZIP SHA-256: 6b875146f45aebae6241b6813e1df7275450522b6159fe43e175ffe5ca8d9cf3
For local engine development, pass `-EngineRepository <path>` to prepare from a verified source checkout instead.
The MoveWise repository also records the change as a Git patch under third_party/pikafish/patches/.
The --rules entry point returns JSON for legal moves and history-based adjudication.
No search or rules algorithms have been modified. The normal UCI entry point remains available.
This integration invokes --rules for adjudication and the original UCI interface for engine moves.
The official pikafish.nnue network is bundled for non-commercial development under its separate NNUE-License (see NNUE-LICENSE.md).
Network source: https://github.com/official-pikafish/Networks/releases/download/master-net/pikafish.nnue
Network SHA-256: 071aefc0730e124876a97609a4a75624d62fa5d3155858c9646a1a8272e9e458
Built for Windows x64/SSE2 with WSL Ubuntu's MinGW-w64 GCC 10.3.0 (static linking).
See MOVEWISE_RULES.md and scripts/build-movewise.ps1 inside the source archive.
