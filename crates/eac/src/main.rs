use eac::{Error, MAX_EAM_SIZE};
use ed25519_dalek::SigningKey;
use mochios_file_publication::PrivateDirectory;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::Path;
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
            eprintln!("usage: eac sign --input FILE --key SEED --output FILE");
            eprintln!("       eac verify --input FILE --public-key KEY");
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
        [command, input_flag, input, key_flag, key]
            if command == "verify" && input_flag == "--input" && key_flag == "--public-key" =>
        {
            let input = read(Path::new(input), MAX_EAM_SIZE)?;
            let key = read(Path::new(key), 32)?;
            eac::verify(
                &input,
                key.as_slice()
                    .try_into()
                    .map_err(|_| Error::Format("public key must be 32 bytes"))?,
            )?;
        }
        _ => return Err(CliError::Usage),
    }
    Ok(())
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
