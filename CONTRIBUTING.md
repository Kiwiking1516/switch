# Contributing

Bug reports and small pull requests are welcome.

## Report a bug
Use the bug template. Say which program you tried, your Mac and macOS version, and what happened.
Remove your user name from any log you paste. Don't attach commercial game or program files.

## Change the code
1. Fork and branch.
2. `cargo run --release -- --self-test` must print `self-test ok`. Add a check there for new logic.
3. Keep the diff small and say in the pull request how you tried it.

Changing `shim/version_ptrfix.c` means rebuilding `shim/version.dll` with `sh shim/build.sh` and committing both.

Only submit code you wrote or may license under MIT. Don't submit code, text or art taken from
commercial products, including anything obtained by decompiling them.
