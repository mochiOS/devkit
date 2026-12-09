use eac::{Error, MAX_EAM_SIZE, MAX_IMPORT_BYTES, MAX_IMPORTS, Source};
use ed25519_dalek::SigningKey;
use mochios_file_publication::PrivateDirectory;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use zeroize::Zeroizing;

enum CliError {
    Usage,
    Input(Error),
    Io(io::Error),
}

impl From<Error> for CliError {
    fn from(error: Error) -> Self {
        Self::Input(error)
    }
}

impl From<io::Error> for CliError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(CliError::Input(error)) => {
            eprintln!("eac: {error}");
            ExitCode::from(1)
        }
        Err(CliError::Usage) => {
            eprintln!(
                "usage: eac check --module NAME --version X.Y.Z --idl FILE --source FILE [--import EAM]"
            );
            eprintln!(
                "       eac compile --module NAME --version X.Y.Z --idl FILE --source FILE [--import EAM] --output FILE"
            );
            eprintln!(
                "       eac bind --idl FILE --lang c|rust --out-dir DIR [--module NAME] [--import EAM]"
            );
            eprintln!("       eac catalog --output FILE --module EAM KEY [--module EAM KEY]...");
            eprintln!("       eac sign --input FILE --key SEED --output FILE");
            eprintln!("       eac verify --input FILE --public-key KEY [--import EAM]");
            ExitCode::from(2)
        }
        Err(CliError::Io(error)) => {
            eprintln!("eac: I/O: {error}");
            ExitCode::from(3)
        }
    }
}

fn run(args: &[OsString]) -> Result<(), CliError> {
    match args {
        [command, output_flag, output, options @ ..]
            if command == "catalog" && output_flag == "--output" =>
        {
            catalog(Path::new(output), options)?;
        }
        [command, options @ ..] if command == "bind" => bind(options)?,
        [command, options @ ..] if command == "compile" || command == "check" => {
            compile(options, command == "compile")?;
        }
        [
            command,
            input_flag,
            input,
            key_flag,
            key,
            output_flag,
            output,
        ] if command == "sign"
            && input_flag == "--input"
            && key_flag == "--key"
            && output_flag == "--output" =>
        {
            let input = read(Path::new(input), MAX_EAM_SIZE)?;
            let key = read_signing_key(Path::new(key))?;
            let artifact = eac::sign(&input, &key)?;
            write_new(Path::new(output), &artifact)?;
        }
        [command, input_flag, input, key_flag, key, options @ ..]
            if command == "verify" && input_flag == "--input" && key_flag == "--public-key" =>
        {
            let mut paths = Vec::new();
            let mut pairs = options.chunks_exact(2);
            if !pairs.remainder().is_empty() {
                return Err(CliError::Usage);
            }
            for pair in &mut pairs {
                let [flag, path] = pair else { unreachable!() };
                if flag != "--import" {
                    return Err(CliError::Usage);
                }
                paths.push(PathBuf::from(path));
            }
            let input = read(Path::new(input), MAX_EAM_SIZE)?;
            let key = read(Path::new(key), 32)?;
            let key = key
                .as_slice()
                .try_into()
                .map_err(|_| Error::Format("public key must be 32 bytes"))?;
            if paths.is_empty() {
                eac::verify(&input, key)?;
            } else {
                let imports = read_imports(&paths)?;
                eac::verify_with_imports(&input, key, &import_refs(&imports))?;
            }
        }
        _ => return Err(CliError::Usage),
    }
    Ok(())
}

fn catalog(output: &Path, args: &[OsString]) -> Result<(), CliError> {
    let modules = args.chunks_exact(3);
    if !modules.remainder().is_empty() || modules.len() == 0 {
        return Err(CliError::Usage);
    }
    if modules.len() > MAX_IMPORTS {
        return Err(Error::Limit.into());
    }
    let mut remaining = MAX_IMPORT_BYTES;
    let mut files = Vec::with_capacity(modules.len());
    for module in modules {
        let [flag, path, key_path] = module else {
            unreachable!()
        };
        if flag != "--module" {
            return Err(CliError::Usage);
        }
        let key: [u8; 32] = read(Path::new(key_path), 32)?
            .try_into()
            .map_err(|_| Error::Format("public key must be 32 bytes"))?;
        let bytes = read(Path::new(path), remaining.min(MAX_EAM_SIZE))?;
        remaining -= bytes.len();
        files.push((bytes, key));
    }
    let modules: Vec<_> = files
        .iter()
        .map(|(bytes, key)| (bytes.as_slice(), key))
        .collect();
    write_new(output, &eac::create_boot_catalog(&modules)?)?;
    Ok(())
}

fn bind(args: &[OsString]) -> Result<(), CliError> {
    let mut pairs = args.chunks_exact(2);
    if !pairs.remainder().is_empty() {
        return Err(CliError::Usage);
    }
    let (mut module, mut language, mut out_dir) = (None, None, None);
    let mut idl = Vec::new();
    let mut imports = Vec::new();
    for pair in &mut pairs {
        let [flag, value] = pair else { unreachable!() };
        match flag.to_str() {
            Some("--module") if module.is_none() => {
                module = Some(value.to_str().ok_or(CliError::Usage)?)
            }
            Some("--lang") if language.is_none() => language = value.to_str(),
            Some("--out-dir") if out_dir.is_none() => out_dir = Some(PathBuf::from(value)),
            Some("--idl") => idl.push(PathBuf::from(value)),
            Some("--import") => imports.push(PathBuf::from(value)),
            _ => return Err(CliError::Usage),
        }
    }
    let dir = out_dir.ok_or(CliError::Usage)?;
    if !matches!(language, Some("c" | "rust")) || idl.is_empty() {
        return Err(CliError::Usage);
    }
    if idl.len() > 64 {
        return Err(Error::Limit.into());
    }
    let idl = read_sources(&idl, &mut (4 * 1024 * 1024))?;
    let imports = read_imports(&imports)?;
    let sources = source_refs(&idl);
    let artifacts = import_refs(&imports);
    let (name, binding) = if language == Some("c") {
        ("effect.h", eac::bind_c(module, &sources, &artifacts)?)
    } else {
        ("effect.rs", eac::bind_rust(module, &sources, &artifacts)?)
    };
    fs::create_dir_all(&dir)?;
    write_new(&dir.join(name), binding.as_bytes())?;
    Ok(())
}

struct CompileOptions {
    module: String,
    version: String,
    idl: Vec<PathBuf>,
    sources: Vec<PathBuf>,
    imports: Vec<PathBuf>,
    output: Option<PathBuf>,
}

fn compile_options(args: &[OsString], produce_output: bool) -> Result<CompileOptions, CliError> {
    let mut options = args.chunks_exact(2);
    if !options.remainder().is_empty() {
        return Err(CliError::Usage);
    }
    let (mut module, mut version, mut output) = (None, None, None);
    let (mut idl, mut sources, mut imports) = (Vec::new(), Vec::new(), Vec::new());
    for pair in &mut options {
        let [flag, value] = pair else { unreachable!() };
        match flag.to_str() {
            Some("--module") if module.is_none() => module = value.to_str().map(str::to_owned),
            Some("--version") if version.is_none() => version = value.to_str().map(str::to_owned),
            Some("--idl") => idl.push(PathBuf::from(value)),
            Some("--source") => sources.push(PathBuf::from(value)),
            Some("--output") if produce_output && output.is_none() => {
                output = Some(PathBuf::from(value))
            }
            Some("--import") => imports.push(PathBuf::from(value)),
            Some("-I") => {
                return Err(Error::Source(
                    "include search directories are unsupported by this compiler".into(),
                )
                .into());
            }
            _ => return Err(CliError::Usage),
        }
    }
    if idl.is_empty() || sources.is_empty() || produce_output != output.is_some() {
        return Err(CliError::Usage);
    }
    if idl.len() + sources.len() > 64 {
        return Err(Error::Limit.into());
    }
    Ok(CompileOptions {
        module: module.ok_or(CliError::Usage)?,
        version: version.ok_or(CliError::Usage)?,
        idl,
        sources,
        imports,
        output,
    })
}

fn compile(args: &[OsString], produce_output: bool) -> Result<(), CliError> {
    let options = compile_options(args, produce_output)?;
    let mut remaining = 4 * 1024 * 1024;
    let idl = read_sources(&options.idl, &mut remaining)?;
    let sources = read_sources(&options.sources, &mut remaining)?;
    let imports = read_imports(&options.imports)?;
    let artifact = eac::compile_with_imports(
        &options.module,
        &options.version,
        &source_refs(&idl),
        &source_refs(&sources),
        &import_refs(&imports),
    )?;
    if let Some(output) = options.output {
        write_new(&output, &artifact)?;
    }
    Ok(())
}

fn read_imports(paths: &[PathBuf]) -> Result<Vec<Vec<u8>>, CliError> {
    if paths.len() > MAX_IMPORTS {
        return Err(Error::Limit.into());
    }
    let mut remaining = MAX_IMPORT_BYTES;
    paths
        .iter()
        .map(|path| {
            let bytes = read(path, remaining.min(MAX_EAM_SIZE))?;
            remaining -= bytes.len();
            Ok(bytes)
        })
        .collect()
}

fn import_refs(imports: &[Vec<u8>]) -> Vec<&[u8]> {
    imports.iter().map(Vec::as_slice).collect()
}

fn read_sources(
    paths: &[PathBuf],
    remaining: &mut usize,
) -> Result<Vec<(String, String)>, CliError> {
    paths
        .iter()
        .map(|path| {
            let input = read(path, (*remaining).min(1024 * 1024))?;
            *remaining -= input.len();
            let text = String::from_utf8(input)
                .map_err(|_| Error::Source(format!("{}: input must be UTF-8", path.display())))?;
            Ok((path.display().to_string(), text))
        })
        .collect()
}

fn source_refs(files: &[(String, String)]) -> Vec<Source<'_>> {
    files
        .iter()
        .map(|(name, text)| Source { name, text })
        .collect()
}

fn read(path: &Path, maximum: usize) -> Result<Vec<u8>, CliError> {
    let file = File::open(path)?;
    if file.metadata()?.len() > maximum as u64 {
        return Err(Error::Limit.into());
    }
    let mut data = Vec::new();
    file.take(maximum as u64 + 1).read_to_end(&mut data)?;
    if data.len() > maximum {
        return Err(Error::Limit.into());
    }
    Ok(data)
}

fn read_signing_key(path: &Path) -> Result<SigningKey, CliError> {
    let mut file = File::open(path)?;
    let mut seed = Zeroizing::new([0; 32]);
    match file.read_exact(seed.as_mut()) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => {
            return Err(Error::Format("secret seed must be 32 bytes").into());
        }
        Err(error) => return Err(error.into()),
    }
    let mut extra = Zeroizing::new([0; 1]);
    if file.read(extra.as_mut())? != 0 {
        return Err(Error::Format("secret seed must be 32 bytes").into());
    }
    Ok(SigningKey::from_bytes(&seed))
}

fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = path
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let staging = PrivateDirectory::new_in(parent, "eac")?;
    {
        let mut file = staging.create_file("output")?;
        file.write_all(bytes)?;
        file.sync_all()?;
    }
    fs::hard_link(staging.path().join("output"), path)
}
