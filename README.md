# Rust Shell Clone

A POSIX-inspired interactive shell written in Rust, built through multi-stage systems challenges. It supports builtins, external process execution, pipelines, command history, and scalar parameter expansion.

## Features

* **Command execution:** Runs both shell builtins and external executables, passing expanded argument lists directly to child processes.
* **Pipelines:** Expands and executes multi-stage pipelines using a shared variable store across stages.
* **Variable management (`declare`):** Stores and inspects shell variables in a `BTreeMap`-backed store, keeping `declare -p` output intact.
* **Command history (`history`):** Records raw command lines prior to expansion so history preserves what was typed.
* **Parameter expansion:**
  * Bare `$VAR` expansion using identifier scanning and validation.
  * Braced `${VAR}` expansion (including embedded text like `stock_${Item}_id` and adjacent expansions like `${Var1}and${Var2}`).
  * Unset variable handling that expands missing names to empty strings while preserving surrounding literals and avoiding extra empty arguments.
  * Safe fallbacks for unclosed or malformed braced expressions so parsing never hangs.

## Usage

Run interactively with Cargo:

```sh
cargo run


Example Session :
declare Variable_1=Value_1
declare Variable_2=Value2
echo $Variable_1$Variable_2
declare Item=widget
echo stock_${Item}_id
echo ${missing1}end ${Item}${missing2}
declare -p Item
history
echo hi | echo $Variable_1${Item}
