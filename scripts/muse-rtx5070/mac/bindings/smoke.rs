//! Standalone direct calls into the official Apple MLX-C ABI pinned by build.sh.
use std::ffi::{c_int, c_void};

#[repr(C)]
struct Array(*mut c_void);
#[repr(C)]
struct Stream(*mut c_void);
const MLX_FLOAT32: c_int = 10;

extern "C" {
    fn mlx_array_new() -> Array;
    fn mlx_array_new_data(
        data: *const c_void,
        shape: *const c_int,
        rank: c_int,
        dtype: c_int,
    ) -> Array;
    fn mlx_array_free(v: Array) -> c_int;
    fn mlx_stream_free(s: Stream) -> c_int;
    fn mlx_default_gpu_stream_new() -> Stream;
    fn mlx_matmul(res: *mut Array, a: Array, b: Array, stream: Stream) -> c_int;
    fn mlx_fast_rms_norm(
        res: *mut Array,
        x: Array,
        weight: Array,
        eps: f32,
        stream: Stream,
    ) -> c_int;
    fn mlx_array_eval(v: Array) -> c_int;
    fn mlx_array_data_float32(v: Array) -> *const f32;
    fn mlx_get_peak_memory(size: *mut usize) -> c_int;
}

// Arguments are borrowed handles. Only the owning wrapper releases them.
struct Owned(Array);
impl Owned {
    fn borrowed(&self) -> Array {
        Array(self.0 .0)
    }
    fn new(data: &[f32], shape: [c_int; 2]) -> Self {
        assert_eq!(data.len(), (shape[0] * shape[1]) as usize);
        // SAFETY: this constructor copies data. Shape, rank, and dtype agree.
        Self(unsafe { mlx_array_new_data(data.as_ptr().cast(), shape.as_ptr(), 2, MLX_FLOAT32) })
    }
}
impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: one release per owning handle, including empty handles.
        unsafe {
            mlx_array_free(self.borrowed());
        }
    }
}

fn main() {
    // SAFETY: this MLX-C revision uses one-pointer structs. The only read is from an
    // evaluated, contiguous 1x2 float32 result before its handle is released.
    unsafe {
        let a = Owned::new(&[1., 2., 3.], [1, 3]);
        let b = Owned::new(&[1., 0., 1., 1., 0., 2.], [3, 2]);
        let mut z = Owned(mlx_array_new());
        let mut y = Owned(mlx_array_new());
        let weight = Owned(mlx_array_new());
        let gpu = mlx_default_gpu_stream_new();
        assert_eq!(
            mlx_matmul(&mut z.0, a.borrowed(), b.borrowed(), Stream(gpu.0)),
            0
        );
        assert_eq!(
            mlx_fast_rms_norm(
                &mut y.0,
                z.borrowed(),
                weight.borrowed(),
                1e-5,
                Stream(gpu.0)
            ),
            0
        );
        assert_eq!(mlx_array_eval(y.borrowed()), 0);
        let data = mlx_array_data_float32(y.borrowed());
        assert!(!data.is_null());
        let mut peak = 0;
        assert_eq!(mlx_get_peak_memory(&mut peak), 0);
        for (idx, value) in [3.0f32, 8.0].iter().enumerate() {
            assert!((*data.add(idx) - value / (36.5f32 + 1e-5).sqrt()).abs() < 1e-5);
        }
        println!(
            "{{\"client\":\"rust\",\"peak_bytes\":{peak},\"output\":[{},{}]}}",
            *data,
            *data.add(1)
        );
        assert_eq!(mlx_stream_free(gpu), 0);
    }
}
