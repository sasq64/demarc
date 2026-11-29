use super::*;

const SMAPS: &str = "\
7000000000-7000100000 rw-p 00000000 00:00 0    [anon:scudo:secondary]
Size:               1024 kB
Pss:                 900 kB
Pss_Dirty:           900 kB
VmFlags: rd wr mr mw me ac
7000200000-7000300000 rw-p 00000000 00:00 0    [anon:scudo:secondary]
Size:               1024 kB
Pss:                 100 kB
7000400000-7000500000 r-xp 00000000 fe:00 12   /data/app/x/lib/libminimarc.so
Size:               1024 kB
Pss:                 300 kB
";

#[test]
fn smaps_are_totalled_by_category_and_name() {
    let smaps = parse_smaps(SMAPS);
    assert_eq!(
        smaps.by_category_pss_kb,
        [
            ("heap: scudo secondary (large blocks)".to_string(), 1000),
            ("shared libraries".to_string(), 300)
        ]
    );
    assert_eq!(smaps.by_name[0].pss_kb, 1000);
    assert_eq!(smaps.by_name[0].size_kb, 2048);
    assert_eq!(smaps.largest_single[0].pss_kb, 900);
}

#[test]
fn meminfo_reads_the_summary_and_the_heap_row() {
    let info = parse_meminfo(
        "  Native Heap   327653   327632       12       56   328728   459076   390233    62317
 App Summary
           Java Heap:    14672                          31476
         Native Heap:   327632                         328728
            Graphics:    97104                          97104
       Private Other:     5504
           TOTAL PSS:   492408            TOTAL RSS:   581056       TOTAL SWAP PSS:      346
",
    );
    assert_eq!(
        info,
        MemInfo {
            total_pss: 492408,
            total_rss: 581056,
            total_swap_pss: 346,
            java_heap: 14672,
            native_heap: 327632,
            graphics: 97104,
            private_other: 5504,
            native_allocated: 390233,
            native_free: 62317,
            ..Default::default()
        }
    );
}
