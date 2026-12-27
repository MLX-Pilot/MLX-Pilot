#ifndef PILOT_MUSE_DFLASH_H
#define PILOT_MUSE_DFLASH_H

#include "muse.h"

#ifdef __cplusplus
extern "C" {
#endif

// One user sequence, on one thread. Load the assistant first, destroy it last.
// All methods are synchronous with respect to borrowed Rust input/output slices.
typedef struct MuseFlash MuseFlash;

MuseFlash *flash_open(const char *weights);
void flash_close(MuseFlash *flash);
int flash_reset(MuseFlash *flash);

// Before decoding, send all but the last prompt ID in unprojected chunks
// (verify=0, output=NULL), then the last ID alone (verify=0, output size 1).
// Verification returns a winner for every input ID. Follow with flash_commit.
int flash_target(MuseFlash *flash, MuseModel *target, const uint32_t *ids,
                 int n, const MusePlane *embedding, int verify, uint32_t *output);

// n inputs = the last teacher ID plus n-1 masks. Both output slices have n-1 entries.
int flash_propose(MuseFlash *flash, MuseModel *target, const uint32_t *ids,
                  int n, const MusePlane *embedding, uint32_t *proposals,
                  float *confidence, size_t *draft_kv_bytes);

// Keep the anchor plus the common prefix. Never commit a rejected proposal.
int flash_commit(MuseFlash *flash, MuseModel *target, int keep);

#ifdef __cplusplus
}
#endif
#endif
