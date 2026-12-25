// GLFS API - Bindings para integração com o kernel Rust
//!
//! Provides safe Rust bindings to the GLFS C++ core library.
//! Currently supports basic filesystem operations.

/// Error type converted from GLFS C++ operations
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum GlfsError {
    Ok = 0,
    NotFound = 1,
    AlreadyExists = 2,
    IoError = 3,
    InvalidParam = 4,
    OutOfSpace = 5,
    InvalidFilesystem = 6,
    NoFreeBlocks = 6, // alias
}

/// Result type for GLFS operations
pub type GlfsResult<T> = Result<T, GlfsError>;

/// Descritor de arquivo GLFS
#[derive(Debug, Clone)]
pub struct GlfsFile {
    /// Descritor interno (file descriptor)
    pub descriptor: i32,
    /// Caminho do arquivo
    pub path: String,
    /// Tamanho atual do arquivo em bytes
    pub size: u64,
    /// Inode number
    pub inode: u32,
}

/// Superblock information
#[derive(Debug, Clone)]
pub struct GlfsSuperblock {
    /// Magic number (0x474C4653)
    pub magic: u32,
    /// Block size in bytes (4096)
    pub block_size: u32,
    /// Total blocks no filesystem
    pub total_blocks: u32,
    /// Free blocks
    pub free_blocks: u32,
}

/// Estrutura de inicialização do GLFS
#[derive(Debug, Clone)]
pub struct GlfsInit {
    /// Device path ou caminho do arquivo filesystem
    /// Ex: "/dev/ram0" para RAM disk ou "glfs:/caminho/para/filesystem"
    pub device_path: String,
    /// Total de blocos no filesystem
    pub total_blocks: u32,
    /// Tamanho do bloco em bytes (padrão: 4096)
    pub block_size: u32,
}

/// API principal do GLFS
pub struct Glfs {
    /// Ponteiro para a estrutura do filesystem (implementação FFI)
    inner: *mut (),
}

/// Handle de arquivo aberto
pub struct GlfsFileHandle {
    /// Ponteiro para a estrutura interna do arquivo
    inner: *mut (),
    /// Flags de abertura (0 = read, 1 = write, 2 = read/write)
    pub flags: u32,
    /// Tamanho atual do arquivo em bytes
    pub size: u64,
}

/// Syscall numbers for GLFS
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum GlfsSyscallId {
    Open = 1,
    Close = 2,
    Read = 3,
    Write = 4,
    Stat = 4, // reuse Stat para o numero 4
    MkDir = 5,
    RmDir = 6,
    Unlink = 7,
}

/// Estrutura de resultado de estatística (stat)
#[derive(Debug, Clone)]
pub struct GlfsStat {
    pub size: u64,
    pub blocks_used: u32,
    pub flags: u16,
    pub reserved: u16,
}

/// Funções FFI para chamadas ao core GLFS C++
extern "C" {
    /// Inicializar filesystem GLFS
    /// Cria ou abre o filesystem e retorna o handle do sistema
    pub fn glfs_init(params: *const GlfsInit) -> *mut ();

    /// Fechar filesystem e liberar recursos
    pub fn glfs_close(fs: *mut ()) -> bool;

    /// Abrir arquivo no filesystem
    /// flags: 0 = read, 1 = write, 2 = read/write
    pub fn glfs_open(fs: *mut (), path: *const u8, flags: u32) -> i32;

    /// Ler de arquivo aberto
    pub fn glfs_read(fs: *mut (), fd: i32, buf: *mut u8, count: u32) -> i32;

    /// Escrever em arquivo
    pub fn glfs_write(fs: *mut (), fd: i32, buf: *const u8, count: u32) -> i32;

    /// Obter estatísticas do arquivo aberto
    pub fn glfs_stat(fs: *mut (), fd: i32, stat: *mut GlfsStat) -> i32;

    /// Criar diretório
    pub fn glfs_mkdir(fs: *mut (), path: *const u8, mode: u32) -> i32;

    /// Remover diretório
    pub fn glfs_rmdir(fs: *mut (), path: *const u8) -> i32;

    /// Remover arquivo
    pub fn glfs_unlink(fs: *mut (), path: *const u8) -> i32;
}

/// Converter GlfsError de/para inteiro
impl From<u32> for GlfsError {
    fn from(code: u32) -> GlfsError {
        match code {
            0 => GlfsError::Ok,
            1 => GlfsError::NotFound,
            2 => GlfsError::AlreadyExists,
            3 => GlfsError::IoError,
            4 => GlfsError::InvalidParam,
            5 => GlfsError::OutOfSpace,
            6 => GlfsError::InvalidFilesystem,
            _ => GlfsError::IoError,
        }
    }
}

/// Converter GlfsError para u32
impl From<GlfsError> for u32 {
    fn from(err: GlfsError) -> u32 {
        match err {
            GlfsError::Ok => 0,
            GlfsError::NotFound => 1,
            GlfsError::AlreadyExists => 2,
            GlfsError::IoError => 3,
            GlfsError::InvalidParam => 4,
            GlfsError::OutOfSpace => 5,
            GlfsError::InvalidFilesystem => 6,
        }
    }
}

/// Helper para criar GlfsInit com valores padrão
impl GlfsInit {
    pub fn new(device_path: &str, total_blocks: u32, block_size: u32) -> Self {
        GlfsInit {
            device_path: device_path.to_string(),
            total_blocks,
            block_size,
        }
    }
}

/// Helper para converter GlfsError para string (debug)
impl std::fmt::Display for GlfsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GlfsError::Ok => write!(f, "GLFS_OK"),
            GlfsError::NotFound => write!(f, "GLFS_ERROR_NOT_FOUND"),
            GlfsError::AlreadyExists => write!(f, "GLFS_ERROR_ALREADY_EXISTS"),
            GlfsError::IoError => write!(f, "GLFS_ERROR_IO"),
            GlfsError::InvalidParam => write!(f, "GLFS_ERROR_INVALID_PARAM"),
            GlfsError::OutOfSpace => write!(f, "GLFS_ERROR_OUT_OF_SPACE"),
            GlfsError::InvalidFilesystem => write!(f, "GLFS_ERROR_INVALID_FILESYSTEM"),
        }
    }
}

impl std::fmt::Display for GlfsSuperblock {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "GLFSSuperblock: magic=0x{:08x}, block_size={}, total_blocks={}, free_blocks={}",
            self.magic, self.block_size, self.total_blocks, self.free_blocks
        )
    }
}

impl std::fmt::Display for GlfsFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "GlfsFile: path={}, size={}, inode={}, fd={}",
            self.path, self.size, self.inode, self.descriptor
        )
    }
}

impl std::fmt::Display for GlfsSuperblock {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "GLFS Superblock: magic=0x{:08x}, blocks={}, free={}",
            self.magic, self.total_blocks, self.free_blocks
        )
    }
}
PYEOF
cat > core/kernel/src/glfs/rust/api.rs