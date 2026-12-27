#ifndef PILOT_MUSE_MLX_H
#define PILOT_MUSE_MLX_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

// Handles belong to the calling thread. All input memory is borrowed for
// the call only. A failed step invalidates the current generation.
typedef struct MuseModel MuseModel;

typedef struct {
    const uint32_t *data;
    size_t words;
} MusePlane;

typedef struct {
    size_t active;
    size_t peak;
    size_t cache;
    size_t kv;
    size_t offloaded;
    uint32_t projections;
    uint32_t matrices[5]; // physical bit width -> count
} MuseMemory;

MuseModel *muse_open(const char *const *shards, size_t count, int fuse, int disk_embedding);
int muse_start(MuseModel *model, int capacity);
int muse_step(MuseModel *model, const uint32_t *tokens, int length,
              const MusePlane *embedding, uint32_t *prediction);
MuseMemory muse_memory(const MuseModel *model);
const char *muse_error(void);
void muse_close(MuseModel *model);

#ifdef __cplusplus
}
#endif
#endif
