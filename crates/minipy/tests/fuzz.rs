//! Garbage in, errors out: nothing may panic or hang.
mod common;
use common::*;
use minipy::mock::MockHardware;
use minipy::{check_syntax, run_program, RunOutcome};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

const VOCAB: &[&str] = &[
    "if",
    "else",
    "elif",
    "while",
    "for",
    "in",
    "def",
    "class",
    "return",
    "import",
    "from",
    "as",
    "try",
    "except",
    "finally",
    "with",
    "lambda",
    "not",
    "and",
    "or",
    "is",
    "None",
    "True",
    "False",
    "pass",
    "break",
    "continue",
    "global",
    "del",
    "raise",
    "x",
    "y",
    "led",
    "LED",
    "Button",
    "sleep",
    "print",
    "range",
    "len",
    "self",
    "time",
    "gpiozero",
    "(",
    ")",
    "[",
    "]",
    "{",
    "}",
    ":",
    ",",
    ".",
    "=",
    "==",
    "+",
    "-",
    "*",
    "/",
    "//",
    "%",
    "**",
    "<",
    ">",
    "!=",
    "+=",
    "->",
    "@",
    "#",
    ";",
    "\n",
    "\n    ",
    "\n        ",
    " ",
    " ",
    " ",
    "0",
    "1",
    "17",
    "0.5",
    "1e3",
    "'str'",
    "\"s\"",
    "'''",
    "f'{x}'",
    "f'{'",
    "\\",
    "\t",
    "$",
    "?",
    "!",
    "é",
    "\u{0}",
    "0x",
    "1_0",
    "...",
    "led.on()",
    "sleep(1)",
    "x = 1",
    "while True:",
    "def f():",
    "if x:",
    "pause()",
];

fn run_quick(src: &str) {
    let _ = check_syntax(src);
    let mut hw = MockHardware::with_stop_at(0.05);
    let out = run_program(src, "main.py", &mut hw);
    if let RunOutcome::Error(e) = &out {
        assert_ne!(e.kind, "InternalError", "internal error on {:?}", src);
    }
}

#[test]
fn random_token_soup() {
    let mut r = Rng(0x1234_5678_9abc_def1);
    for _ in 0..3000 {
        let n = 1 + r.below(40);
        let mut s = String::new();
        for _ in 0..n {
            s.push_str(VOCAB[r.below(VOCAB.len())]);
            if r.below(3) == 0 {
                s.push(' ');
            }
        }
        run_quick(&s);
    }
}

#[test]
fn random_bytes() {
    let mut r = Rng(0xdead_beef_cafe_f00d);
    for _ in 0..1500 {
        let n = r.below(80);
        let s: String = (0..n)
            .map(|_| char::from_u32(r.below(0x250) as u32).unwrap_or('?'))
            .collect();
        run_quick(&s);
    }
}

fn corpus() -> Vec<String> {
    let dir = format!("{}/tests/programs", env!("CARGO_MANIFEST_DIR"));
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| std::fs::read_to_string(e.unwrap().path()).unwrap())
        .collect();
    v.sort();
    v
}

#[test]
fn truncated_and_mutated_corpus() {
    let mut r = Rng(42);
    for src in corpus() {
        let cs: Vec<char> = src.chars().collect();
        if cs.is_empty() {
            continue;
        }
        for _ in 0..12 {
            let cut = r.below(cs.len());
            let s: String = cs[..cut].iter().collect();
            run_quick(&s);
        }
        for _ in 0..6 {
            // delete a random line
            let lines: Vec<&str> = src.lines().collect();
            let k = r.below(lines.len().max(1));
            let s: String = lines
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != k)
                .map(|(_, l)| format!("{}\n", l))
                .collect();
            run_quick(&s);
            // flip a character
            let mut m = cs.clone();
            let k = r.below(m.len());
            m[k] = VOCAB[r.below(VOCAB.len())].chars().next().unwrap_or('x');
            run_quick(&m.iter().collect::<String>());
        }
    }
}

#[test]
fn deep_nesting_is_an_error_not_a_crash() {
    for src in [
        "(".repeat(100_000),
        format!("{}1{}", "(".repeat(5000), ")".repeat(5000)),
        format!("{}1{}", "[".repeat(5000), "]".repeat(5000)),
        format!("x = {}1{}", "{'a':".repeat(2000), "}".repeat(2000)),
        format!("x = 1{}", "+1".repeat(50_000)),
        format!("x = {}1", "-".repeat(20_000)),
        format!("x = {}y", "not ".repeat(20_000)),
        format!("x = {}1", "lambda: ".repeat(5000)),
        format!("x = 1{}", " if 1 else 2".repeat(5000)),
        format!("x = a{}", ".b".repeat(30_000)),
        format!("x = f(){}", "()".repeat(30_000)),
        (0..300)
            .map(|i| format!("{}if x:\n", " ".repeat(i)))
            .collect::<String>(),
        format!("x = f'{{'{}", "f'{{".repeat(500)),
    ] {
        let _ = check_syntax(&src);
        let mut hw = MockHardware::with_stop_at(0.05);
        let out = run_program(&src, "main.py", &mut hw);
        if let RunOutcome::Error(e) = &out {
            assert_ne!(e.kind, "InternalError");
        }
    }
}

#[test]
fn runtime_nasties() {
    for src in [
        "x = [1]\nx.append(x)\nprint(len(x))\n",
        "d = {}\nd[0] = d\nprint(len(d))\n",
        "def f(*a, **k): return f(*a, **k)\nf()\n",
        "class A:\n    def __getitem__(self, i): return self[i]\nA()[0]\n",
        "class A:\n    def __repr__(self): return repr(self)\nprint(A())\n",
        "x = 2\nfor i in range(100): x = x * x\n",
        "print(10**100)\n",
        "print(1 << 100)\n",
        "print(-9223372036854775808 // -1)\n",
        "print(9223372036854775807 + 1)\n",
        "print(abs(-9223372036854775808))\n",
        "print(int('9'*40))\n",
        "print(round(1e300, -300), round(float('nan')) if False else 0)\n",
        "print(float('nan') == float('nan'), sorted([3, float('nan'), 1]))\n",
        "print('%d' % 'x')\n",
        "print('%s %s' % (1,))\n",
        "print('{}'.format())\n",
        "print('{0.x}'.format(1))\n",
        "print('a'[10])\n",
        "print([][0])\n",
        "x = 'abc'\nx[0] = 'z'\n",
        "del x\n",
        "import math\nmath.factorial(10**6)\n",
        "range(10**18)[10**17]\nprint(len(range(10**18)))\n",
        "print(list(range(0, 10, 0)))\n",
        "print(chr(-1))\n",
        "print(chr(0x110000))\n",
        "print(sum([[1],[2]], []))\n",
        "while True:\n    try:\n        break\n    finally:\n        pass\n",
        "from gpiozero import LED\nfor i in range(40): LED(i)\n",
        "from gpiozero import *\nprint(Button)\n",
        "import time\ntime.sleep(float('nan'))\n",
        "import time\ntime.sleep(float('inf'))\n",
        "import time\ntime.sleep(-1)\n",
        "import random\nrandom.randint(5, 1)\n",
        "import random\nrandom.choice([])\n",
        "print(min([]))\n",
        "print(max())\n",
        "x = 1 if 0 else\n",
        "class A(A): pass\n",
        "def f(a, a): pass\n",
        "print(*5)\n",
        "print(**5)\n",
        "f = lambda: f()\nf()\n",
        "print(1 if True else 2 if False else 3)\n",
        "from gpiozero import LED\nl = LED(17)\nl.blink(0, 0)\nimport time\ntime.sleep(1)\n",
        "from gpiozero import PWMLED\nl = PWMLED(17)\nl.pulse(0, 0)\nimport time\ntime.sleep(1)\n",
        "from gpiozero import Servo\ns = Servo(17)\ns.value = 5\n",
        "from gpiozero import LEDBoard\nb = LEDBoard(17, 18)\nb.value = (1,)\n",
        "import RPi.GPIO as G\nG.setmode(G.BCM)\nG.setup([17, 18], G.OUT)\nG.output([17, 18], [1])\n",
        "import RPi.GPIO as G\nG.setmode(G.BOARD)\nG.setup(1, G.OUT)\n",
        "import RPi.GPIO as G\nG.cleanup()\nG.cleanup(5)\n",
    ] {
        let mut hw = MockHardware::with_stop_at(2.0);
        let out = run_program(src, "main.py", &mut hw);
        if let RunOutcome::Error(e) = &out {
            assert_ne!(e.kind, "InternalError", "internal error for {:?}", src);
        }
    }
}

#[test]
fn many_runs_in_a_row_do_not_leak_threads_or_state() {
    for _ in 0..200 {
        assert_eq!(out("print(1)"), "1\n");
    }
}
