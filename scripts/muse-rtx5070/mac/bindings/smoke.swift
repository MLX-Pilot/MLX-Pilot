// The same ABI as smoke.rs, using the Swift compiler's C importer.
import Foundation
func tensor(_ values: [Float], _ shape: [Int32]) -> mlx_array {
    precondition(shape.count == 2 && values.count == Int(shape[0] * shape[1]))
    return values.withUnsafeBufferPointer { data in
        shape.withUnsafeBufferPointer { dims in
            mlx_array_new_data(data.baseAddress, dims.baseAddress, 2, MLX_FLOAT32)
        }
    }
}
let gpu = mlx_default_gpu_stream_new()
let a = tensor([1,2,3], [1,3])
let b = tensor([1,0,1,1,0,2], [3,2])
let none = mlx_array_new()
var z = mlx_array_new()
var y = mlx_array_new()
defer {
    for v in [y,z,a,b,none] { mlx_array_free(v) }
    mlx_stream_free(gpu)
}
precondition(mlx_matmul(&z, a, b, gpu) == 0)
precondition(mlx_fast_rms_norm(&y, z, none, 1e-5, gpu) == 0)
precondition(mlx_array_eval(y) == 0)
let actual = mlx_array_data_float32(y)!
var peak = 0
precondition(mlx_get_peak_memory(&peak) == 0)
for (i, v) in [Float(3), Float(8)].enumerated() {
    precondition(abs(actual[i] - v / sqrt(36.5 + 1e-5)) < 1e-5)
}
print("{\"client\":\"swift\",\"peak_bytes\":\(peak),\"output\":[\(actual[0]),\(actual[1])]}")
