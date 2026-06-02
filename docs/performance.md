# 性能:从 5 万到 100 万(以及为什么需要 WAL)

> 本章把撮合引擎的性能讲到"懂":每个优化阶段为什么有效、为什么非要 WAL、
> 延迟单位差多少量级,并用**真实可跑的测试**说话。文中的实测数字来自一台
> Apple M4 Pro(arm64),只为建立量级直觉,不同机器会有出入——重点是**比例**,
> 不是绝对值。复现脚本见文末。

---

## 一、为什么需要 WAL(Write-Ahead Log)

先回答最根本的问题,因为它决定了后面所有性能讨论的边界。

引擎把全部状态放在内存里(订单簿、余额、持仓)。内存快,但有一个致命问题:**断电、崩溃、被 kill,内存就没了。** 用户刚下的单、刚成的交,凭空消失。对一个碰钱的系统,这是不可接受的。

有两条路把状态变持久:

1. **每次状态变化都写数据库**——但数据库慢(毫秒级),还要处理"写一半崩了怎么办"。把它放在撮合的关键路径上,吞吐直接塌。
2. **预写日志(WAL)**——在应用一条命令**之前**,先把这条命令(不是状态,是"输入")追加到一个本地文件并 `fsync` 落盘。

WAL 赢在三点:

- **顺序写最快**。append-only 是磁盘最友好的访问模式,没有随机寻址。
- **崩溃可恢复**。重启时把 WAL 里的命令从头重放一遍,内存状态逐字节重建。因为引擎是**确定性**的(同样输入→同样输出),重放结果和崩溃前一模一样。
- **"先写后做"保证不丢单**。命令落盘成功了,才去改内存、才给用户回"成功"。所以"你的单子被接受了"="它已经在磁盘上了"。哪怕下一微秒进程就挂,这单也还在。

> 这就是为什么数据库被降级成**异步镜像**:真相在 WAL + 内存,数据库只是为了
> 方便查询和看历史,慢一点、崩一下都不影响撮合。

**WAL 的代价,就是 `fsync`。** 而 `fsync` 恰好是整个系统最慢的一步——慢到值得单独优化(见阶段 S1)。这把我们引向延迟的量级问题。

---

## 二、延迟的量级:差的不是一点,是数量级

工程师最容易犯的错,是对"快"和"慢"没有量级感。下面这张表(经典的 "latency numbers every programmer should know",量级值 + 本机实测锚点)建立直觉:

| 操作 | 量级 | 直觉类比(把 1ns 放大成 1 秒) |
|---|---|---|
| L1 缓存命中 | ~1 ns | 1 秒 |
| 分支预测失败 | ~3 ns | 3 秒 |
| 访问主存(RAM) | ~100 ns | 1.5 分钟 |
| **本机实测:数组价位更新** | **0.7 ns** | — |
| **本机实测:BTreeMap 价位更新** | **12 ns** | — |
| **本机实测:一次 `Vec::new`+丢弃** | **~12 ns** | — |
| 互斥锁(无竞争)一上一下 | ~17 ns | 17 秒 |
| SSD 随机读 | ~16 μs | 4.5 小时 |
| **本机实测:批量后摊销的单条 append** | **~6.9 μs** | ~2 小时 |
| 同机房网络往返 | ~0.5 ms | ~6 天 |
| **本机实测:单条 `fsync` 落盘** | **~3.8 ms** | ~44 天 |
| 跨大洲网络往返 | ~150 ms | ~5 年 |

读这张表只需记住一件事:**`fsync`(毫秒)比内存操作(纳秒)慢了大约一百万倍。** 所以"每条命令 fsync 一次"会让一个本可以每秒几十万笔的引擎,掉到每秒几百笔。这不是优化问题,是数量级灾难——也正是阶段 S1 要解决的第一件事。

---

## 三、性能阶梯:一级一级往上爬(单线程撮合核)

| 阶段 | 做什么 | 单簿吞吐 | 关键瓶颈被解决 |
|---|---|---|---|
| **S0 朴素正确** | BTreeMap 价位 + HashMap 订单 + 每条 fsync | ~数百–数千/s | (还没优化) |
| **S1 批量 fsync** | group commit:攒一批 / 每 1ms 才 fsync 一次 | 跳到 ~10万+/s | 磁盘 |
| **S2 热路径零分配** | 对象池、复用事件缓冲 | ×2–3 | 分配器 |
| **S3 换数据结构** | 价位定长数组 + 侵入式链表 + slab 订单索引 | ~30万–80万/s | 缓存/算法 |
| **S4 机械同理** | 线程钉核、环形队列、I/O 移出撮合线程、批处理 | ~100万+/s | 一切开销 |
| **S5 按市场分片** | 每市场一簿一线程,跨簿并行 | 聚合数百万/s | 单核上限 |

下面逐阶讲"为什么",每个都对应文末一个可跑的测试。

### S0 — 朴素正确

先把正确性做对:价格-时间优先、限价/市价、自成交防护。数据结构用最直觉的:`BTreeMap<price, qty>` 存价位,`HashMap<OrderId, Order>` 存订单,`VecDeque` 存每个价位的 FIFO 队列。durability 用最直觉的"每条 fsync"。

这版能跑、能测、好懂——但慢。慢在两个地方:**每条 fsync(S1 解决)**和**到处分配 + 树查找(S2/S3 解决)**。**永远从 S0 开始**:先正确,再快。没有正确性,性能毫无意义。

### S1 — 批量 fsync(group commit):解决最大的瓶颈

实测:**每条 fsync 只有 261 笔/秒;攒 1000 条只 fsync 一次,变成 14.5 万笔/秒——558 倍。**

原理:`fsync` 的成本几乎和"刷多少数据"无关,是固定的"等磁盘确认"开销(~毫秒)。所以把 N 条命令的数据连续写好,只在最后 `fsync` 一次,这一次的成本被 N 条摊薄。

生产做法不是"攒满 N 条"(会饿死延迟),而是**后台定时 + 攒批二选一先到**:每 1ms 或每攒够 K 条就 fsync 一次。代价:一条命令最多等 1ms 才"确认持久"。用 1ms 的延迟,换几百倍吞吐,还不丢单——这是交易系统里最划算的一笔交易。

> 关键:group commit 让 durability **离开单命令的关键路径**,但仍然"先持久后回复"。

### S2 — 热路径零分配

实测:**每次 `Vec::new` 13.2 ns/op;复用一个缓冲 0.8 ns/op——16.7 倍。**

原理:撮合每秒几十万次,如果每次成交都 `Vec::new`/`Box::new`,分配器(和随之而来的缓存抖动)就成了热点。把订单放进**对象池**、把事件写进一个**复用的缓冲**(每轮 `clear()` 而不是重新分配),热路径上一次堆分配都不做。Rust 没有 GC,这一步收益尤其干净。

### S3 — 换数据结构(Zhulong 的先天红利)

实测:**BTreeMap 价位 12.1 ns/op;定长数组 0.7 ns/op——16.9 倍。**

通用交易所价格范围巨大,只能用树(`BTreeMap`,O(log n),且对缓存不友好)。**但预测市场价格就是 1–99 分(整数)**,所以订单簿可以直接是一个**定长数组**,每格一条 FIFO 队列:

- 价位查找 O(1),内存连续、缓存友好。
- 最优买/卖价:用一个 128-bit 位图标记哪些价位非空,`count-leading-zeros` 一条指令定位(比实测里那个线性 rev-scan 还快)。
- 价位内 FIFO 用**侵入式链表**,订单句柄是整数,O(1) 插入/撤销,不重分配。
- 订单索引用 **slab + 整数句柄**替代 `HashMap<OrderId>`。

别人要费劲优化的"价位结构",我们靠"价格空间本来就小"几乎白拿。这是预测市场比通用撮合更容易上高性能的根本原因。

### S4 — 机械同理(LMAX 式):压榨最后一个数量级

到这里算法已经不是瓶颈了,瓶颈是**各种系统开销**。LMAX Disruptor 当年单线程做到每秒数百万,靠的就是这些:

- **线程钉核**(pin to core):撮合线程独占一个 CPU 核,没有上下文切换、没有迁移。
- **环形队列**(ring buffer)替代 mpsc:无锁、缓存行对齐、天然批处理。
- **I/O 移出撮合线程**:WAL 写盘、网络、事件广播都交给别的线程,撮合线程只做撮合。
- **批处理**:一次从队列取一批命令处理,摊薄每次的固定开销。
- 热循环里避免虚函数分发、避免分支预测失败。

这一阶是工程量最大的,留到引擎跑通、且基准证明前面都做到位之后再上。

### S5 — 按市场分片:越过单核上限

单核终有上限。但**不同市场的簿是互相独立的**——市场 A 的撮合和市场 B 毫无关系。所以按市场分片:N 个撮合核,各自单写自己那批簿,跨簿天然并行,聚合吞吐随核数近似线性增长。这就是"数百万/秒"对一个多市场场所的真实含义:**单簿 ~100 万,聚合随分片扩展。**

---

## 三点五、成熟交易所站在哪(对照)

这些目标不是空想。下面是成熟场所公开口径的位置,当**数量级**看(口径不一:订单/消息/成交、单品种/整场所、只撮合/端到端):

| 场所 | 吞吐(公开口径) | 延迟(公开口径) |
|---|---|---|
| LMAX(Disruptor) | 单线程约 600 万笔/秒 | 几十微秒 |
| 纳斯达克 INET | 每秒 100 万+ 消息 | p99.99 < 100 µs |
| CME Globex | 峰值日约 2000 万笔 | 入口到撮合中位 ~52 µs |
| 币安 | 约 140 万笔/秒(官方);2022 峰值一秒 650 万笔成交 | — |
| Hyperliquid | 约 20 万笔/秒,全链上 | 订单 ~0.2s 终局 |

- 我们 S5 目标(单簿 ~100 万/秒 + 分片)落在 LMAX 单线程和大场所的数量级里,不是追够不着的数。
- Hyperliquid 全链上 ~20 万/秒,正是 M4 上链结算要迈过的门槛——够得着。
- 来源:LMAX Disruptor 论文、Nasdaq INET、CME Globex、Binance、Hyperliquid 文档(公开报道口径,仅供定位)。

## 四、确定性和性能是一伙的

一个反直觉但重要的点:**让引擎确定性的那些选择,正好也让它快。**

单线程、无锁、命令顺序处理——既是"同一日志→同一状态"的来源,也消灭了锁竞争和多核缓存乒乓。WAL"先写后做"把 durability 上了关键路径,而 group commit 正是"既持久又快"的解。所以 MVP(单进程)的架构本身就是通往百万级的正确底座,**不用为性能推倒重来**,只往上加(S1→S5)。

---

## 五、测试用例(真实可跑)

### 5.1 独立基准(无依赖,建立量级直觉)

下面这个程序就是本文三个实测数字的来源。`rustc -O` 编译即可跑:

```rust
// perfdemo.rs — build: rustc -O perfdemo.rs && ./perfdemo
use std::collections::BTreeMap;
use std::fs::OpenOptions;
use std::io::Write;
use std::time::Instant;

fn main() { bench_fsync(); bench_pricelevels(); bench_alloc(); }

// (1) 为什么要 group commit:每条 fsync vs 批量后一次 fsync
fn bench_fsync() {
    let n = 1000u64;
    let path = std::env::temp_dir().join("perfdemo_wal.bin");
    let payload = [0u8; 64];
    let mut f = OpenOptions::new().create(true).write(true).truncate(true).open(&path).unwrap();
    let t = Instant::now();
    for _ in 0..n { f.write_all(&payload).unwrap(); f.sync_all().unwrap(); }
    let per = t.elapsed();
    let mut f = OpenOptions::new().create(true).write(true).truncate(true).open(&path).unwrap();
    let t = Instant::now();
    for _ in 0..n { f.write_all(&payload).unwrap(); }
    f.sync_all().unwrap();
    let batched = t.elapsed();
    let _ = std::fs::remove_file(&path);
    println!("fsync/写: {:.0} ops/s | 批量: {:.0} ops/s | {:.0}x",
        n as f64 / per.as_secs_f64(), n as f64 / batched.as_secs_f64(),
        per.as_secs_f64() / batched.as_secs_f64());
}

// (2) 为什么定长数组打败 BTreeMap(价格 1..99)
fn bench_pricelevels() {
    let n = 5_000_000u64;
    let mut book: BTreeMap<u64, u64> = BTreeMap::new();
    let mut s = 0u64;
    let t = Instant::now();
    for i in 0..n { let p = 1 + (i % 99); *book.entry(p).or_insert(0) += 1;
        if let Some((&p, _)) = book.iter().next_back() { s ^= p; } }
    let bt = t.elapsed();
    let mut arr = [0u64; 100]; let mut s2 = 0u64;
    let t = Instant::now();
    for i in 0..n { let p = (1 + (i % 99)) as usize; arr[p] += 1;
        let mut best = 0; for q in (1..100).rev() { if arr[q] != 0 { best = q; break; } } s2 ^= best as u64; }
    let ar = t.elapsed();
    println!("BTreeMap: {:.1} ns/op | array: {:.1} ns/op | {:.1}x (s{s} s2{s2})",
        bt.as_nanos() as f64 / n as f64, ar.as_nanos() as f64 / n as f64,
        bt.as_secs_f64() / ar.as_secs_f64());
}

// (3) 为什么热路径不能分配
fn bench_alloc() {
    let n = 5_000_000u64; let mut s = 0u64;
    let t = Instant::now();
    for i in 0..n { let mut v: Vec<u64> = Vec::new(); v.push(i); v.push(i ^ 7); s ^= v.iter().sum::<u64>(); }
    let a = t.elapsed();
    let mut buf: Vec<u64> = Vec::with_capacity(8);
    let t = Instant::now();
    for i in 0..n { buf.clear(); buf.push(i); buf.push(i ^ 7); s ^= buf.iter().sum::<u64>(); }
    let r = t.elapsed();
    println!("Vec::new: {:.1} ns/op | 复用: {:.1} ns/op | {:.1}x (s{s})",
        a.as_nanos() as f64 / n as f64, r.as_nanos() as f64 / n as f64,
        a.as_secs_f64() / r.as_secs_f64());
}
```

**本机(Apple M4 Pro)真实输出:**
```
== (1) WAL durability: 1000 appends of 64B ==
  fsync-per-write :   3832.505 ms total | 3832505.4 ns/op |        261 ops/s
  batch+1 fsync   :      6.873 ms total |    6873.5 ns/op |     145486 ops/s
  speedup         : 558x
== (2) Price levels: 5000000 update+best-bid ops (price 1..99) ==
  BTreeMap   :      12.1 ns/op |    82728155 ops/s
  array[100] :       0.7 ns/op |  1396745583 ops/s
  speedup    : 16.9x
== (3) Hot-path allocation: 5000000 ops emitting 2 events ==
  Vec::new each :      13.2 ns/op |    75639579 ops/s
  reused buffer :       0.8 ns/op |  1261047406 ops/s
  speedup       : 16.7x
```

### 5.2 仓内基准(Criterion,随引擎一起演进)

引擎建好后,每一层都上 [Criterion](https://github.com/bheisler/criterion.rs) 基准,放在 `crates/engine/benches/`。骨架:

```rust
// crates/engine/benches/matching.rs
use criterion::{criterion_group, criterion_main, Criterion, BatchSize};

fn bench_match_10k(c: &mut Criterion) {
    c.bench_function("match 10k crossing orders", |b| {
        b.iter_batched(
            || build_prefilled_book(10_000), // setup: 不计时
            |mut book| run_crossing_orders(&mut book, 10_000),
            BatchSize::SmallInput,
        );
    });
}

criterion_group!(benches, bench_match_10k);
criterion_main!(benches);
```

配套的吞吐回归测试(防止某次改动悄悄变慢):

```rust
// tests/throughput.rs — 不是精确基准,是"别掉下及格线"的护栏
#[test]
fn matching_sustains_minimum_throughput() {
    let mut engine = Engine::new();
    seed_market_and_funds(&mut engine);
    let n = 100_000;
    let start = std::time::Instant::now();
    for cmd in generate_crossing_orders(n) { engine.process_command(&cmd); }
    let ops = n as f64 / start.elapsed().as_secs_f64();
    assert!(ops > 50_000.0, "throughput regressed: {ops:.0} ops/s");
}
```

---

## 六、测量纪律

- **没有数字就不优化。** 先 profile,定位真正的瓶颈(十有八九一开始是 fsync 或分配,不是"算法")。
- **每一阶都留下基准数字**,这样下一阶的收益看得见,回归也挡得住。
- **区分两种数**:`bench_*`(Criterion,精确、做决策用)和 `tests/throughput`(护栏、防退化用)。
- 报告性能时永远带上机器和条件;"5 万/秒"脱离上下文没有意义。

---

## 路线小结

S0 正确 → S1 批量 fsync(解磁盘)→ S2 零分配(解分配器)→ S3 定长数组(解缓存/算法,预测市场红利)→ S4 机械同理(解系统开销)→ S5 分片(越过单核)。每一步都是"加",不是"重写"。这就是从 5 万到 100 万的路。
