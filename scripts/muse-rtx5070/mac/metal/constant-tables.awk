# Experiment only. Read ggml-metal-embed-mul_mv.metal from a b13514 build.
# Replace the cooperative LUT loads in three kernel bodies with constant pointers.
# Leave the shader arguments, dispatch, threadgroup allocation and math unchanged.
/^void kernel_mul_mv_iq2_xxs_f32_impl\(/ { table = "iq2xxs_grid" }
/^void kernel_mul_mv_iq3_xxs_f32_impl\(/ { table = "iq3xxs_grid" }
/^void kernel_mul_mv_iq3_s_f32_impl\(/   { table = "iq3s_grid" }
table && /threadgroup uint(32|64)_t \* svalues/ {
    skip = 1
    count++
    width = (table == "iq2xxs_grid" ? "64" : "32")
    print "    constant uint" width "_t * svalues = " table ";"
    if (table != "iq3s_grid") print "    constant uint8_t * ssigns = ksigns_iq2xs;"
}
skip && /device const float \* y4 =/ { skip = 0 }
skip { next }
table && /^}/ { table = "" }
table { gsub("const threadgroup uint", "constant uint") }
{ print }
END { if (skip || table || count != 3) exit 1 }
