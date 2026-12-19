#pragma once

namespace mlx_pilot {
void load();
bool enabled();
bool auditing();
void down(const unsigned long long* groups, const int* starts, const int* group_count,
          const int* destination, const void* activations, float* output,
          unsigned long long offset, unsigned int grid_y, void* stream);
void report();
} // namespace mlx_pilot
