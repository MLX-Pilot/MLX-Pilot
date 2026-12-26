import Foundation
import MLX
let a = MLXArray([Float(1),2,3], [1,3])
let b = MLXArray([Float(1),0,1,1,0,2], [3,2])
let z = matmul(a, b, stream: .gpu)
let y = MLXFast.rmsNorm(z, eps: 1e-5, stream: .gpu)
let values = y.asArray(Float.self)
for (i, v) in [Float(3), Float(8)].enumerated() {
    precondition(abs(values[i] - v / sqrt(36.5 + 1e-5)) < 1e-5)
}
print("{\"client\":\"mlx-swift\",\"output\":\(values)}")
