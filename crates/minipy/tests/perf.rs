mod common;
use common::*;
use std::time::Instant;

fn timed(name: &str, src: &str, expect: &str) {
    let t = Instant::now();
    let o = out(src);
    let dt = t.elapsed().as_secs_f64();
    eprintln!("{:<28} {:>7.3}s", name, dt);
    assert_eq!(o, expect);
    assert!(dt < 20.0, "{} took {}s", name, dt);
}

#[test]
fn loops_are_fast_enough() {
    timed(
        "for-range 1e6",
        "t = 0\nfor i in range(1000000):\n    t += i * 2\nprint(t)",
        "999999000000\n",
    );
    timed(
        "while 1e6",
        "i = 0\nwhile i < 1000000:\n    i += 1\nprint(i)",
        "1000000\n",
    );
    timed(
        "function calls 3e5",
        "def f(a, b):\n    return a + b\nt = 0\nfor i in range(300000):\n    t = f(t, i)\nprint(t)",
        "44999850000\n",
    );
    timed(
        "list comp 1e6",
        "print(len([x * x for x in range(1000000)]))",
        "1000000\n",
    );
    timed(
        "method calls + attrs 3e5",
        "class C:\n    def __init__(self): self.n = 0\n    def inc(self): self.n += 1\nc = C()\nfor i in range(300000):\n    c.inc()\nprint(c.n)",
        "300000\n",
    );
    timed(
        "dict/str 2e5",
        "d = {}\nfor i in range(200000):\n    d[str(i)] = i\nprint(len(d), d['777'])",
        "200000 777\n",
    );
    timed("sort 2e5", "import random\nl = [random.random() for _ in range(200000)]\nl.sort()\nprint(l[0] <= l[1])", "True\n");
}
