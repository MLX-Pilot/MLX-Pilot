#ifdef MUSE_NORMALIZED
// A near tie that collapses after BF16 normalization, a large logit and
// a small margin that would disappear if all rows shared one normalizer.
extern "C" int flash_choice_test() {
    try {
        mx::set_default_device(mx::Device::gpu);
        const float data[] = {0.f, 0.0001220703125f, -1.f, -1.f,
                              0.f, 0.25f, 12.f, -1.f,
                              0.f, 0.015625f, -1.f, -1.f};
        const auto logits = array(data, Shape{1, 3, 4}, mx::bfloat16);
        const auto block = target_choice(logits);
        require(block.shape() == Shape{1, 3}, "wrong winner shape");
        for (int i = 0; i < 3; ++i) {
            auto row = mx::take(logits, i, 1);
            auto dense = mx::argmax(row - mx::logsumexp(row, true)).item<uint32_t>();
            auto first = target_choice(mx::reshape(row, {1, 1, 4})).item<uint32_t>();
            auto trial = mx::take(block, i, 1).item<uint32_t>();
            require(first == dense && trial == dense, "wrong normalized target ID");
            if (i == 0) require(dense != mx::argmax(row).item<uint32_t>(), "expected BF16 tie");
            if (i == 2) require(dense == 1, "lost the within-row margin");
        }
        return 0;
    } catch (...) { record_error(); return -1; }
}
#endif

// Synthetic Metal test of exactly the same KV and Trial code used for
// verification. Even the small-model executable tests real 2048-entry rings.
extern "C" int flash_kv_test() {
    try {
        mx::set_default_device(mx::Device::gpu);
        auto make = [](int first, int n) {
            auto ids = mx::astype(mx::remainder(mx::arange(first, first + n), array(241)), mx::bfloat16);
            return mx::broadcast_to(mx::reshape(ids, {1, 1, n, 1}), kv_shape(n));
        };
        auto append = [&](KV &cache, int first, int n) {
            auto k = make(first, n);
            auto v = make(first + 71, n);
            cache.update(k, v, n);
        };
        auto verify = [&](const KV &cache, int offset) {
            const int count = std::min(offset, cache.size);
            require(cache.valid == count && cache.cursor >= 0 && cache.cursor < cache.size,
                "invalid committed KV length/cursor");
            auto chronological = [&](const array &x) {
                if (count == cache.size && cache.cursor != 0) {
                    return mx::concatenate({range(x, cache.cursor, count), range(x, 0, cache.cursor)}, 2);
                }
                return range(x, 0, count);
            };
            auto k = mx::array_equal(chronological(cache.keys), make(offset - count, count));
            auto v = mx::array_equal(chronological(cache.values), make(offset - count + 71, count));
            mx::eval(k, v);
            require(k.item<bool>() && v.item<bool>(), "wrong committed KV values");
        };
        for (const int start : {2030, 2042, 2047, 2048, 2051}) {
            std::vector<KV> original{KV(2048), KV(4096)};
            for (auto &c : original) {
                append(c, 0, std::min(start, 2048));
                for (int i = 2048; i < start; ++i) append(c, i, 1);
                mx::eval(c.keys, c.values);
            }
            for (const int n : {1, 2, 8, 16}) {
                for (int keep = 1; keep <= n; ++keep) {
                    auto caches = original;
                    Trial trial;
                    trial.begin(caches, n);
                    for (auto &c : caches) {
                        append(c, start, n);
                        mx::eval(c.keys, c.values);
                    }
                    trial.commit(caches, keep);
                    for (auto &c : caches) {
                        verify(c, start + keep);
                        append(c, start + keep, 1);
                        verify(c, start + keep + 1);
                    }
                }
            }
        }
        return 0;
    } catch (...) { record_error(); return -1; }
}
