use super::paths::{inside_any, is_discard_device, is_path_like, normalize, resolve, uses_outside_variable};
use super::read_access::{holds_secrets, only_reads};
use super::shell_words::{parse, Segment};
use super::tool_risk::{program_needs_attention, Program};

const MAX_DEPTH: usize = 4;
const DYNAMIC: char = '$';
const PIECE_BREAKS: [char; 12] = ['=', ',', '"', '\'', '(', ')', ' ', '\t', '\n', ';', '|', '`'];
// Palavras que só envolvem o programa de verdade.
const WRAPPERS: [&str; 18] = [
    "if", "then", "elif", "else", "while", "until", "do", "!", "{", "time", "exec", "command", "builtin", "nohup", "env", "timeout",
    "xargs", "rtk",
];
const LOOP_HEADERS: [&str; 6] = ["for", "case", "done", "fi", "esac", "}"];
const DIRECTORY_CHANGES: [&str; 5] = ["cd", "chdir", "pushd", "set-location", "sl"];
const POSIX_SHELLS: [&str; 5] = ["sh", "bash", "zsh", "dash", "ksh"];
const POWERSHELLS: [&str; 2] = ["powershell", "pwsh"];
const INTERPRETERS: [&str; 15] = [
    "cmd", "python", "py", "node", "deno", "bun", "ruby", "perl", "php", "npx", "bunx", "uvx", "sudo", "wsl", "start-process",
];
const EVALUATORS: [&str; 3] = ["eval", "iex", "invoke-expression"];
const FIND_EXEC: [&str; 4] = ["-exec", "-execdir", "-ok", "-okdir"];
const FIND_FILTERS: [&str; 6] = ["-name", "-iname", "-path", "-ipath", "-regex", "-iregex"];
const DELETE_PROGRAMS: [&str; 9] = ["rm", "rmdir", "del", "erase", "rd", "ri", "remove-item", "unlink", "shred"];
const GIT_DIR: &str = ".git";
const HOME: &str = "~";
const ARGUMENTS_FROM_INPUT: &str = "xargs";

// No modo auto só isto vai ao usuário: o que não dá para desfazer, publica, sai do projeto, traz código novo ou não se
// deixa entender. Ler passa em qualquer pasta, menos credenciais; editar, testar e compilar passam dentro do projeto.
pub(super) fn command_needs_attention(command: &str, base: &str, roots: &[String]) -> bool {
    CommandReview { base, roots, cwd: base.to_string(), read_outside: false }.demands(command, 0)
}

// Programas que executam o que vier nos argumentos: liberar a raiz deles liberaria qualquer comando.
pub(super) fn runs_other_commands(program: &str) -> bool {
    let name = Program::new(program, &[]).name;
    let name = name.as_str();
    WRAPPERS.contains(&name)
        || POSIX_SHELLS.contains(&name)
        || POWERSHELLS.contains(&name)
        || EVALUATORS.contains(&name)
        || INTERPRETERS.iter().any(|interpreter| name.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.') == *interpreter)
}

struct CommandReview<'a> {
    base: &'a str,
    roots: &'a [String],
    cwd: String,
    // Já leu algo de fora: um `$f` ou `xargs` seguinte pode carregar um caminho de lá.
    read_outside: bool,
}

impl CommandReview<'_> {
    fn demands(&mut self, command: &str, depth: usize) -> bool {
        if depth > MAX_DEPTH {
            return true;
        }
        let Some(parsed) = parse(command) else {
            return true;
        };
        parsed.nested.iter().any(|inner| self.demands(inner, depth + 1))
            || parsed.segments.iter().any(|Segment { words, outputs }| {
                self.segment_demands(words, depth) || outputs.iter().any(|output| self.output_demands(output))
            })
    }

    fn segment_demands(&mut self, all_words: &[String], depth: usize) -> bool {
        let words = strip_wrappers(all_words);
        let Some(first) = words.first() else {
            return false;
        };
        if first.starts_with(DYNAMIC) && !first.contains('=') {
            return true;
        }
        let program = Program::new(first, &words[1..]);
        if LOOP_HEADERS.contains(&program.name.as_str()) {
            return self.read_demands(words);
        }
        if DIRECTORY_CHANGES.contains(&program.name.as_str()) {
            return self.change_directory(program.args);
        }
        if let Some(demands) = self.inline_script_demands(&program, depth) {
            return demands;
        }
        if program.name == "find" && (deletes_unfiltered(program.args) || self.find_exec_demands(program.args, depth)) {
            return true;
        }
        if !first.contains(['/', '\\']) && only_reads(&program) {
            return self.read_demands(program.args);
        }
        let from_outside = self.read_outside
            && program.name != "git"
            && (all_words.iter().any(|word| word == ARGUMENTS_FROM_INPUT) || words.iter().any(|word| word.contains(DYNAMIC)));
        from_outside
            || !self.in_project()
            || program_needs_attention(&program)
            || (DELETE_PROGRAMS.contains(&program.name.as_str()) && self.delete_demands(program.args))
            || words.iter().any(|word| self.leaves_project(word))
    }

    // Os caminhos relativos seguintes partem da pasta nova.
    fn change_directory(&mut self, args: &[String]) -> bool {
        let target = args.iter().find(|arg| !arg.starts_with('-')).map_or(HOME, String::as_str);
        let unknown = target.contains(DYNAMIC) || target.contains('%');
        // Variável não resolve para um caminho: fica como está e conta como fora do projeto.
        self.cwd = if unknown { normalize(target) } else { resolve(target, &self.cwd) };
        !self.in_project() && holds_secrets(&self.cwd)
    }

    fn in_project(&self) -> bool {
        inside_any(&self.cwd, self.roots)
    }

    fn read_demands(&mut self, words: &[String]) -> bool {
        self.read_outside |= !self.in_project() || words.iter().any(|word| self.leaves_project(word));
        words.iter().any(|word| self.reads_secret(word))
    }

    // Dentro do projeto o agente já lê tudo, inclusive o `.env`.
    fn reads_secret(&self, word: &str) -> bool {
        std::iter::once(word).chain(word.split(PIECE_BREAKS)).filter(|piece| !piece.is_empty()).any(|piece| {
            let located = resolve(piece, &self.cwd);
            (uses_outside_variable(piece) || !inside_any(&located, self.roots)) && holds_secrets(&located)
        })
    }

    fn output_demands(&self, output: &str) -> bool {
        // `2>&1` aponta para outro canal, não para um arquivo.
        let is_channel = output.chars().all(|c| c.is_ascii_digit());
        if is_channel || is_discard_device(output) {
            return false;
        }
        !self.in_project() || self.leaves_project(output) || (self.read_outside && output.contains(DYNAMIC))
    }

    // `bash -c`, `cmd /c`, `powershell -Command` e `eval` levam outro comando dentro.
    fn inline_script_demands(&mut self, program: &Program, depth: usize) -> Option<bool> {
        let name = program.name.as_str();
        let args = program.args;
        if EVALUATORS.contains(&name) {
            return Some(args.is_empty() || self.demands(&args.join(" "), depth + 1));
        }
        let is_powershell = POWERSHELLS.contains(&name);
        if name != "cmd" && !is_powershell && !POSIX_SHELLS.contains(&name) {
            return None;
        }
        if is_powershell && args.iter().any(|arg| is_encoded_command(arg)) {
            return Some(true);
        }
        let flag = args.iter().position(|arg| {
            let arg = arg.to_lowercase();
            match name {
                "cmd" => arg == "/c" || arg == "/k",
                _ if is_powershell => arg == "-c" || arg.starts_with("-com"),
                _ => arg.starts_with('-') && !arg.starts_with("--") && arg.ends_with('c'),
            }
        });
        if let Some(index) = flag {
            // Num shell POSIX só a palavra seguinte é o script; o resto são os parâmetros dele.
            let script = match POSIX_SHELLS.contains(&name) {
                true => args.get(index + 1).cloned().unwrap_or_default(),
                false => args[index + 1..].join(" "),
            };
            return Some(self.demands(&script, depth + 1));
        }
        // Sem script nem arquivo, o shell executa o que chegar pela entrada.
        let reads_input = args.iter().all(|arg| arg.starts_with('-') && !arg.starts_with("--"));
        reads_input.then_some(true)
    }

    fn find_exec_demands(&mut self, args: &[String], depth: usize) -> bool {
        args.iter()
            .position(|arg| FIND_EXEC.contains(&arg.as_str()))
            .is_some_and(|index| depth <= MAX_DEPTH && self.segment_demands(&args[index + 1..], depth + 1))
    }

    fn delete_demands(&self, args: &[String]) -> bool {
        args.iter().filter(|arg| !is_option(arg)).any(|arg| {
            if arg.contains(DYNAMIC) || arg.contains('%') {
                return true;
            }
            let wipes_folder = arg == "*" || arg.ends_with("/*") || arg.ends_with("\\*");
            let target = resolve(if wipes_folder { arg.trim_end_matches('*') } else { arg }, &self.cwd);
            let whole_project = target == self.base || self.roots.contains(&target) || self.base.starts_with(&format!("{target}/"));
            whole_project || target.split('/').any(|part| part == GIT_DIR) || !inside_any(&target, self.roots)
        })
    }

    fn leaves_project(&self, word: &str) -> bool {
        if is_discard_device(word) {
            return false;
        }
        if uses_outside_variable(word) {
            return true;
        }
        if is_path_like(word) {
            return self.is_outside(word);
        }
        // `--saida=C:/x` e código em linha trazem o caminho no meio da palavra.
        word.split(PIECE_BREAKS).any(|piece| is_path_like(piece) && !is_discard_device(piece) && self.is_outside(piece))
    }

    fn is_outside(&self, path: &str) -> bool {
        !inside_any(&resolve(path, &self.cwd), self.roots)
    }
}

fn deletes_unfiltered(args: &[String]) -> bool {
    args.iter().any(|arg| arg == "-delete") && !args.iter().any(|arg| FIND_FILTERS.contains(&arg.as_str()))
}

fn is_encoded_command(arg: &str) -> bool {
    let arg = arg.to_lowercase();
    arg == "-e" || arg == "-ec" || arg.starts_with("-en")
}

// `/s` e `/q` são opções do cmd.
fn is_option(arg: &str) -> bool {
    arg.starts_with('-') || matches!(arg.to_lowercase().as_str(), "/s" | "/q" | "/f")
}

fn is_assignment(word: &str) -> bool {
    word.split_once('=').is_some_and(|(name, _)| {
        !name.is_empty() && !name.starts_with(|c: char| c.is_ascii_digit()) && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

fn strip_wrappers(words: &[String]) -> &[String] {
    let mut rest = words;
    let mut wrapped = false;
    while let Some(word) = rest.first() {
        let is_wrapper = WRAPPERS.contains(&word.to_lowercase().as_str());
        // Opções, `{}` e a duração do timeout pertencem ao envoltório, não ao programa.
        let wrapper_arg = wrapped && (word.starts_with('-') || word == "{}" || word.starts_with(|c: char| c.is_ascii_digit()));
        if !is_wrapper && !wrapper_arg && !is_assignment(word) {
            break;
        }
        wrapped |= is_wrapper;
        rest = &rest[1..];
    }
    rest
}
