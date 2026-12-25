// GLFS Block Manager - Versão 0.1.0
// Gerenciamento de blocos de filesystem minimal
// Futuro: ext2/ext4 support

#pragma once

#include <cstdint>
#include <vector>
#include <string>
#include <cstring>

namespace glfs::core {

    // Tamanho do bloco em bytes (padrão: 4KB)
    constexpr std::size_t BLOCK_SIZE = 4096;

    // Magic number do GLFS
    constexpr uint32_t GLFS_MAGIC = 0x474C4653; // "GLFS"

    // Superbloco do GLFS
    struct [[packed]] Superblock {
        uint32_t magic;          // Magic number para validação (0x474C4653)
        uint16_t block_size;     // Tamanho do bloco (4096)
        uint32_t total_blocks;   // Total de blocos no filesystem
        uint32_t free_blocks;    // Blocos livres
        uint32_t inode_table_start; // Bloco inicial da tabela de inodes
        uint32_t bitmap_start;   // Bloco inicial do bitmap de bits
    };

    // Estrutura de um inode GLFS
    struct [[packed]] Inode {
        uint32_t size;           // Tamanho do arquivo em bytes
        uint16_t flags;          // Flags (apenas leitura, escrita, etc.)
        uint16_t links;          // Número de links duros
        uint32_t blocks;         // Quantidade de blocos alocados
        uint32_t direct[7];      // Blocos diretos (até 7 blocos)
        uint32_t indirect;       // Bloco indireto (ponteiro para outro bloco de ponteiros)
    };

    // Mapeamento de bitmap de bits
    class Bitmap {
    private:
        std::vector<uint8_t> bits_;
        std::size_t size_; // Em bits

    public:
        Bitmap(std::size_t num_bits) : size_(num_bits) {
            bits_.resize((num_bits + 7) / 8, 0);
        }

        bool test(std::size_t pos) const {
            return (bits_[pos / 8] & (1U << (pos % 8))) != 0;
        }

        void set(std::size_t pos) {
            bits_[pos / 8] |= (1U << (pos % 8));
        }

        void clear(std::size_t pos) {
            bits_[pos / 8] &= ~(1U << (pos % 8));
        }

        // Encontrar um bit livre
        std::size_t find_free() {
            for (std::size_t i = 0; i < size_; ++i) {
                if (!test(i)) return i;
            }
            return (std::size_t)-1; // Nenhum livre
        }

        // Contar bits livres
        std::size_t count_free() const {
            std::size_t count = 0;
            for (std::size_t i = 0; i < size_; ++i) {
                if (!test(i)) ++count;
            }
            return count;
        }
    };

    // Gerenciador de blocos do filesystem
    class BlockManager {
    protected:
        Superblock sb_;
        Bitmap bitmap_;
        // Ponteiro para dados do filesystem (em RAM para testing)
        // Em produção, isso seria leitura/escrita de disco
        std::vector<std::vector<uint8_t>> blocks_; // Cada bloco é BLOCK_SIZE bytes

    public:
        BlockManager(std::size_t total_blocks)
            : sb_(),
              bitmap_(total_blocks),
              blocks_(total_blocks, std::vector<uint8_t>(BLOCK_SIZE, 0)) {
            // Inicializar superbloco
            sb_.magic = GLFS_MAGIC;
            sb_.block_size = BLOCK_SIZE;
            sb_.total_blocks = total_blocks;
            sb_.free_blocks = total_blocks;
            sb_.inode_table_start = 1; // Bloco 0 = superbloco, bloco 1 = início de inodes/bitmap
            sb_.bitmap_start = 2; // Bloco 2 = bitmap (assumindo 1 bloco para bitmap)
        }

        // Ler bloco do filesystem (a partir de "disco em RAM")
        bool read_block(std::size_t block_idx, std::vector<uint8_t>& out_data) {
            if (block_idx >= blocks_.size()) return false;
            if (out_data.size() < BLOCK_SIZE) out_data.resize(BLOCK_SIZE);
            out_data = blocks_[block_idx];
            return true;
        }

        // Escrever bloco no filesystem
        bool write_block(std::size_t block_idx, const std::vector<uint8_t>& data) {
            if (block_idx >= blocks_.size()) return false;
            if (data.size() > BLOCK_SIZE) return false;
            blocks_[block_idx] = data;
            // Atualizar bitmap e superbloco
            if (block_idx < bitmap_.size()) bitmap_.set(block_idx);
            if (sb_.free_blocks < blocks_.size()) sb_.free_blocks = blocks_.size() - 1; // -1 para superbloco
            return true;
        }

        // Alocar um novo bloco (já está "ocupado" ao ser criado)
        std::size_t allocate_block() {
            std::size_t idx = bitmap_.find_free();
            if (idx == (std::size_t)-1) return (std::size_t)-1; // Sem espaço
            bitmap_.set(idx);
            // O bloco já existe em blocks_ (já foi criado no constructor)
            // Decrementar free_blocks
            if (sb_.free_blocks > 0) sb_.free_blocks--;
            return idx;
        }

        // Liberar um bloco
        void free_block(std::size_t idx) {
            if (idx >= bitmap_.size()) return;
            bitmap_.clear(idx);
            if (sb_.free_blocks < blocks_.size()) sb_.free_blocks++;
        }

        // Getter do superbloco
        Superblock get_superblock() const { return sb_; }

        // Verificar se blocos são válidos
        bool is_valid_block(std::size_t idx) const {
            return idx < blocks_.size();
        }
    };

    // Gerenciador de inodes
    class InodeManager {
    private:
        // Em um sistema real, isso seria um array de inodes no disco
        // Aqui usamos um mapa simples: inode_number -> Inode
        // Para testing, usamos um número fixado de inodes máximo
        static const std::size_t MAX_INODES = 1024;
        Inode inodes_[MAX_INODES];
        Bitmap inode_bitmap_; // Quais inodes estão livres

    public:
        InodeManager() : inode_bitma_(MAX_INODES) {
            // Inicializar todos os inodes como livres
            for (std::size_t i = 0; i < MAX_INODES; ++i) {
                inodes_[i].size = 0;
                inodes_[i].links = 0;
                inodes_[i].blocks = 0;
                // direct[0..6] = 0
                inodes_[i].indirect = 0;
            }
        }

        // Criar um novo inode
        bool create_inode(uint32_t inumber) {
            if (inumber >= MAX_INODES) return false;
            if (inode_bitma_.test(inumber)) return false; // Já existe
            // Inode já está zerado pelo constructor, apenas marcamos como usado
            inode_bitma_.set(inumber);
            return true;
        }

        // Remover um inode
        bool remove_inode(uint32_t inumber) {
            if (inumber >= MAX_INODES) return false;
            if (!inode_bitma_.test(inumber)) return false; // Não existe
            inode_bitma_.clear(inumber);
            // Zerar o inode
            inodes_[inumber] = {};
            return true;
        }

        // Lookup um inode
        bool lookup_inode(uint32_t inumber, Inode& out_inode) {
            if (inumber >= MAX_INODES) return false;
            if (!inode_bitma_.test(inumber)) return false; // Não alocado
            out_inode = inodes_[inumber];
            return true;
        }

        // Verificar se inode existe
        bool exists(uint32_t inumber) const {
            return inumber < MAX_INODES && inode_bitma_.test(inumber);
        }
    };
}
PYEOF
cat > core/kernel/src/glfs/core/block_manager.hpp