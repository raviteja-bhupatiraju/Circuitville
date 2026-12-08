mod common;
use common::*;

fn p(src: &str) -> String {
    out(src)
}

#[test]
fn arithmetic() {
    assert_eq!(
        p("print(1+2*3, (1+2)*3, 7//2, -7//2, 7%3, -7%3, 2**10, 2**-1, 7/2)"),
        "7 9 3 -4 1 2 1024 0.5 3.5\n"
    );
    assert_eq!(
        p("print(1e3, 1.5e-7, 10/4, 3.0*2, 0.1+0.2, 1/3)"),
        "1000.0 1.5e-07 2.5 6.0 0.30000000000000004 0.3333333333333333\n"
    );
    assert_eq!(p("print(abs(-3), abs(-2.5), round(2.5), round(3.5), round(2.675, 2), round(1234, -2), divmod(7, 2), divmod(-7, 2))"), "3 2.5 2 4 2.67 1200 (3, 1) (-4, 1)\n");
    assert_eq!(
        p("print(True + True, 5 & 3, 5 | 3, 5 ^ 3, ~5, 1 << 4, 256 >> 2)"),
        "2 1 7 6 -6 16 64\n"
    );
    assert_eq!(
        p("print(10 // 3.0, 10 % 3.5, -2 ** 2, (-2) ** 2, 2 ** 0.5)"),
        "3.0 3.0 -4 4 1.4142135623730951\n"
    );
    assert_eq!(
        p("print(1e16, 1e15, 123456789012345678.0, 1e-5, 0.0001, float('inf'), -float('inf'))"),
        "1e+16 1000000000000000.0 1.2345678901234568e+17 1e-05 0.0001 inf -inf\n"
    );
    assert_eq!(p("print(int('42'), int(' 7 '), int(3.9), int(-3.9), float('2.5'), int('ff', 16), int('0x1f', 0), str(12), bool(0), bool('a'))"), "42 7 3 -3 2.5 255 31 12 False True\n");
}

#[test]
fn strings() {
    assert_eq!(p("s = 'Hello, World'\nprint(s.upper(), s.lower(), len(s), s[0], s[-1], s[7:], s[:5], s[::-1], s[::2])"), "HELLO, WORLD hello, world 12 H d World Hello dlroW ,olleH Hlo ol\n");
    assert_eq!(p("print('a,b,c'.split(','), ' a  b '.split(), ','.join(['x','y']), 'abc'.replace('b','X'), '  hi '.strip(), 'abc'.startswith('ab'), 'abc'.find('c'), 'abc'.find('z'))"), "['a', 'b', 'c'] ['a', 'b'] x,y aXc hi True 2 -1\n");
    assert_eq!(p("print('5'.zfill(3), 'ab'.ljust(4)+'|', 'ab'.rjust(4), 'ab'.center(6)+'|', 'x'*3, 'abc' < 'abd', 'a' in 'cat', 'title case'.title(), 'cap'.capitalize())"), "005 ab  |   ab   ab  | xxx True True Title Case Cap\n");
    assert_eq!(p("print('%d items, %s, %.2f, %5d|%-5d|%05.1f %x %%' % (3, 'x', 3.14159, 42, 42, 2.5, 255))"), "3 items, x, 3.14,    42|42   |002.5 ff %\n");
    assert_eq!(p("print('{} and {}'.format('a', 'b'), '{0}{1}{0}'.format('x','y'), '{name}!'.format(name='bob'), '{:>5}|{:<5}|{:^5}'.format('a','b','c'), '{:.3f}'.format(2/3), '{:5d}'.format(42), '{:,}'.format(1234567))"), "a and b xyx bob!     a|b    |  c   0.667    42 1,234,567\n");
}

#[test]
fn fstrings() {
    assert_eq!(p("x = 3.14159\nn = 7\nname = 'bob'\nprint(f'{x:.2f} {n:03d} {n:>5}| {name!r} {n*2} {x:8.3f}| {{braces}} {n:x} {n:b} {name:^9}|')"), "3.14 007     7| 'bob' 14    3.142| {braces} 7 111    bob   |\n");
    assert_eq!(p("d = {'a': 1}\nl = [10, 20]\nprint(f\"{d['a']} {l[1]} {len(l)} {'yes' if d else 'no'}\")"), "1 20 2 yes\n");
    assert_eq!(
        p("w = 6\nprint(f'{3.5:{w}.2f}|{\"x\":>{w}}|')"),
        "  3.50|     x|\n"
    );
    assert_eq!(
        p("v = 5\nprint(f'{v=}', f'{v:+d}', f'{0.5:%}', f'{1234.5:,.1f}', f'{255:#x}')"),
        "v=5 +5 50.000000% 1,234.5 0xff\n"
    );
}

#[test]
fn control_flow() {
    assert_eq!(p("for i in range(3):\n    print(i, end=' ')\nprint()\nfor i in range(10, 0, -3): print(i, end=',')\nprint()"), "0 1 2 \n10,7,4,1,\n");
    assert_eq!(p("i = 0\nwhile i < 5:\n    i += 1\n    if i == 2: continue\n    if i == 4: break\n    print(i)\nelse:\n    print('no')\nprint('end', i)"), "1\n3\nend 4\n");
    assert_eq!(
        p("for x in [1,2]:\n    pass\nelse:\n    print('done')"),
        "done\n"
    );
    assert_eq!(p("x = 5\nif x > 3 and x < 10: print('mid')\nelif x > 10: print('big')\nelse: print('small')\nprint(1 < x < 10, 1 < x < 3, x if x else 0, None or 'd', 0 and 1, not x)"), "mid\nTrue False 5 d 0 False\n");
    assert_eq!(p("a, b = 1, 2\na, b = b, a\nprint(a, b)\nx, *rest = [1,2,3]\nprint(x, rest)\n(c, d), e = (1, 2), 3\nprint(c, d, e)\nfor i, (k, v) in enumerate({'a':1}.items()): print(i, k, v)"), "2 1\n1 [2, 3]\n1 2 3\n0 a 1\n");
    assert_eq!(p("a = b = 3\na += 1\nb *= 2\nc = 7\nc //= 2\nc **= 2\nd = 10\nd %= 4\nd -= 1\nprint(a, b, c, d)"), "4 6 9 1\n");
}

#[test]
fn functions_and_closures() {
    assert_eq!(p("def f(a, b=2, *args, c=5, **kw):\n    return a, b, args, c, kw\nprint(f(1))\nprint(f(1, 3, 4, 5, c=6, z=7))\nprint(f(*[1, 2], **{'c': 9}))"), "(1, 2, (), 5, {})\n(1, 3, (4, 5), 6, {'z': 7})\n(1, 2, (), 9, {})\n");
    assert_eq!(p("def counter():\n    n = 0\n    def inc():\n        nonlocal n\n        n += 1\n        return n\n    return inc\nc = counter()\nc(); c()\nprint(c())"), "3\n");
    assert_eq!(p("x = 1\ndef f():\n    global x\n    x = 5\nf()\nprint(x)\nadd = lambda a, b=1: a + b\nprint(add(2), add(2, 3), (lambda: 'z')())"), "5\n3 5 z\n");
    assert_eq!(p("fs = [lambda n=i: n for i in range(3)]\nprint([f() for f in fs])\ndef fact(n): return 1 if n <= 1 else n * fact(n-1)\nprint(fact(10))"), "[0, 1, 2]\n3628800\n");
    assert_eq!(p("def f(): pass\nprint(f(), f.__name__)"), "None f\n");
}

#[test]
fn collections() {
    assert_eq!(p("l = [3,1,2]\nl.append(5)\nl.sort()\nprint(l, l[-1], l[1:3], len(l), sum(l), min(l), max(l), sorted(l, reverse=True), l.index(2))\nl.insert(0, 9); l.remove(1); print(l, l.pop(), l)"), "[1, 2, 3, 5] 5 [2, 3] 4 11 1 5 [5, 3, 2, 1] 1\n[9, 2, 3] 5 [9, 2, 3]\n");
    assert_eq!(p("d = {'a': 1, 'b': 2}\nd['c'] = 3\nprint(d, d.get('z'), d.get('a'), list(d.keys()), list(d.values()), 'a' in d, len(d))\ndel d['a']\nprint(d, d.pop('b'), d.setdefault('q', 7), d)"), "{'a': 1, 'b': 2, 'c': 3} None 1 ['a', 'b', 'c'] [1, 2, 3] True 3\n{'c': 3, 'q': 7} 2 7 {'c': 3, 'q': 7}\n");
    assert_eq!(p("s = {1, 2, 3}\ns.add(2); s.add(4)\nprint(s, 2 in s, len(s), {1,2} | {2,3}, {1,2} & {2,3}, set([1,1,2]))"), "{1, 2, 3, 4} True 4 {1, 2, 3} {2} {1, 2}\n");
    assert_eq!(p("t = (1, 2, 3)\nprint(t, t[0], t[-1], t[1:], len(t), (1,), t + (4,), t * 2, tuple([1,2]), 2 in t)"), "(1, 2, 3) 1 3 (2, 3) 3 (1,) (1, 2, 3, 4) (1, 2, 3, 1, 2, 3) (1, 2) True\n");
    assert_eq!(p("print(list(zip([1,2,3], 'ab')), list(enumerate(['a','b'], 1)), list(reversed([1,2,3])), list(map(lambda x: x*2, [1,2])), list(filter(None, [0,1,2])), any([0,1]), all([1,0]))"), "[(1, 'a'), (2, 'b')] [(1, 'a'), (2, 'b')] [3, 2, 1] [2, 4] [1, 2] True False\n");
    assert_eq!(p("l = list(range(10))\nprint(l[::3], l[-3:], l[:-7], l[8:2:-2], l[100:])\nl[1:3] = [9]\nprint(l)\ndel l[0]\nprint(l[:3])\nm = [[0]*2 for _ in range(2)]\nm[0][1] = 5\nprint(m)"), "[0, 3, 6, 9] [7, 8, 9] [0, 1, 2] [8, 6, 4] []\n[0, 9, 3, 4, 5, 6, 7, 8, 9]\n[9, 3, 4]\n[[0, 5], [0, 0]]\n");
    assert_eq!(p("words = ['b', 'a', 'c']\nprint(sorted(words, key=lambda w: -ord(w)), max(words, key=lambda w: w), dict(a=1, b=2), dict([('x', 1)]), {k: v for k, v in zip('ab', [1, 2])})"), "['c', 'b', 'a'] c {'a': 1, 'b': 2} {'x': 1} {'a': 1, 'b': 2}\n");
}

#[test]
fn comprehensions() {
    assert_eq!(p("print([x*x for x in range(5) if x % 2 == 0], {x % 3 for x in range(10)}, [(i, j) for i in range(2) for j in range(2)], sum(x for x in range(4)), ','.join(str(i) for i in range(3)))"), "[0, 4, 16] {0, 1, 2} [(0, 0), (0, 1), (1, 0), (1, 1)] 6 0,1,2\n");
    assert_eq!(p("x = 10\n[x for x in range(3)]\nprint(x)"), "10\n");
}

#[test]
fn classes() {
    let src = "class Animal:\n    sound = '...'\n    count = 0\n    def __init__(self, name):\n        self.name = name\n        Animal.count += 1\n    def speak(self):\n        return f'{self.name} says {self.sound}'\n    def __str__(self):\n        return 'Animal(' + self.name + ')'\nclass Dog(Animal):\n    sound = 'woof'\n    def __init__(self, name, tricks=0):\n        super().__init__(name)\n        self.tricks = tricks\n    def speak(self):\n        return super().speak() + '!'\na = Animal('generic')\nd = Dog('rex', 3)\nprint(a.speak(), '|', d.speak(), d.tricks, Animal.count)\nprint(a, str(d), isinstance(d, Animal), isinstance(a, Dog), type(d).__name__, hasattr(d, 'tricks'), getattr(d, 'zzz', 'dflt'))\nd.name = 'max'\nprint(d.name, d.__class__.__name__)\n";
    assert_eq!(p(src), "generic says ...! | rex says woof! 3 2\nAnimal(generic) Animal(rex) True False Dog True dflt\nmax Dog\n".replace("generic says ...!", "generic says ..."));
}

#[test]
fn dunder_methods() {
    let src = "class V:\n    def __init__(self, x): self.x = x\n    def __add__(self, o): return V(self.x + o.x)\n    def __eq__(self, o): return self.x == o.x\n    def __lt__(self, o): return self.x < o.x\n    def __repr__(self): return f'V({self.x})'\n    def __len__(self): return self.x\n    def __getitem__(self, i): return i * 2\nprint(V(1) + V(2), V(1) == V(1), V(1) < V(2), len(V(3)), V(2)[4], sorted([V(3), V(1)]), [V(1)])\n";
    assert_eq!(p(src), "V(3) True True 3 8 [V(1), V(3)] [V(1)]\n");
}

#[test]
fn exceptions() {
    assert_eq!(p("try:\n    1/0\nexcept ZeroDivisionError as e:\n    print('caught', e)\nfinally:\n    print('fin')"), "caught division by zero\nfin\n");
    assert_eq!(p("try:\n    x = [1][5]\nexcept (KeyError, IndexError) as e:\n    print(type(e).__name__, e)\nelse:\n    print('else')"), "IndexError list index out of range\n");
    assert_eq!(p("try:\n    {}['k']\nexcept KeyError as e:\n    print('KeyError', e)\ntry:\n    int('x')\nexcept ValueError as e:\n    print(e)\ntry:\n    undefined_name\nexcept NameError as e:\n    print(e)\ntry:\n    None.foo\nexcept AttributeError as e:\n    print(e)"), "KeyError 'k'\ninvalid literal for int() with base 10: 'x'\nname 'undefined_name' is not defined\n'NoneType' object has no attribute 'foo'\n");
    assert_eq!(p("class MyErr(Exception):\n    pass\ndef f():\n    raise MyErr('boom')\ntry:\n    f()\nexcept Exception as e:\n    print(type(e).__name__, e, e.args)\ntry:\n    raise ValueError\nexcept ValueError as e:\n    print(repr(e), str(e) == '')"), "MyErr boom ('boom',)\nValueError() True\n");
    assert_eq!(p("def f():\n    try:\n        return 'try'\n    finally:\n        print('cleanup')\nprint(f())\ntry:\n    try:\n        raise ValueError('a')\n    except ValueError:\n        raise\nexcept Exception as e:\n    print('re-raised', e)"), "cleanup\ntry\nre-raised a\n");
    assert_eq!(p("for i in range(3):\n    try:\n        if i == 1: continue\n        print(i)\n    finally:\n        print('f', i)"), "0\nf 0\nf 1\n2\nf 2\n");
    assert_eq!(p("try:\n    assert 1 == 2, 'math broke'\nexcept AssertionError as e:\n    print(e)\nimport sys\ntry:\n    sys.exit(3)\nexcept SystemExit:\n    print('exit caught')"), "math broke\nexit caught\n");
}

#[test]
fn with_statement() {
    let src = "class Ctx:\n    def __enter__(self):\n        print('enter')\n        return 5\n    def __exit__(self, a, b, c):\n        print('exit', a is None)\nwith Ctx() as v:\n    print('body', v)\n";
    assert_eq!(p(src), "enter\nbody 5\nexit True\n");
    assert_eq!(p("from gpiozero import LED\nwith LED(17) as led:\n    led.on()\nled2 = LED(17)\nprint('ok')"), "ok\n");
}

#[test]
fn error_messages() {
    let e = err("x = 1\nprint(y)\n");
    assert_eq!(
        (e.kind.as_str(), e.message.as_str(), e.line),
        ("NameError", "name 'y' is not defined", 2)
    );
    assert_eq!(e.traceback, "Traceback (most recent call last):\n  File \"main.py\", line 2, in <module>\n    print(y)\nNameError: name 'y' is not defined\n");
    let e = err("def f(a):\n    return a + 'x'\nf(1)\n");
    assert_eq!(e.kind, "TypeError");
    assert_eq!(
        e.message,
        "unsupported operand type(s) for +: 'int' and 'str'"
    );
    assert_eq!(e.line, 2);
    assert!(
        e.traceback.contains("line 3, in <module>") && e.traceback.contains("line 2, in f"),
        "{}",
        e.traceback
    );
    assert_eq!(err("1/0").message, "division by zero");
    assert_eq!(err("1//0").kind, "ZeroDivisionError");
    assert_eq!(
        err("'a' + 1").message,
        "can only concatenate str (not \"int\") to str"
    );
    assert_eq!(err("len(5)").message, "object of type 'int' has no len()");
    assert_eq!(err("[1,2][5]").message, "list index out of range");
    assert_eq!(err("{}['x']").message, "'x'");
    assert_eq!(
        err("int('abc')").message,
        "invalid literal for int() with base 10: 'abc'"
    );
    assert_eq!(
        err("x = None\nx[0]").message,
        "'NoneType' object is not subscriptable"
    );
    assert_eq!(err("5()").message, "'int' object is not callable");
    assert_eq!(
        err("def f(a): pass\nf()").message,
        "f() missing 1 required positional argument: 'a'"
    );
    assert_eq!(
        err("def f(a): pass\nf(1, 2)").message,
        "f() takes 1 positional argument but 2 were given"
    );
    assert_eq!(
        err("def f(a): pass\nf(b=1)").message,
        "f() got an unexpected keyword argument 'b'"
    );
    assert_eq!(
        err("a, b = [1]").message,
        "not enough values to unpack (expected 2, got 1)"
    );
    assert_eq!(
        err("a, b = [1,2,3]").message,
        "too many values to unpack (expected 2)"
    );
    assert_eq!(
        err("1 < 'a'").message,
        "'<' not supported between instances of 'int' and 'str'"
    );
    assert_eq!(
        err("for x in 5: pass").message,
        "'int' object is not iterable"
    );
    assert_eq!(
        err("x = 1\ndef f():\n    x += 1\nf()").message,
        "cannot access local variable 'x' where it is not associated with a value"
    );
    assert_eq!(
        err("import math\nmath.sqrt(-1)").message,
        "math domain error"
    );
    assert_eq!(err("input()").kind, "EOFError");
    assert_eq!(err("open('f')").kind, "FileNotFoundError");
    assert_eq!(err("import nosuchmodule").kind, "ModuleNotFoundError");
    assert_eq!(
        err("import nosuchmodule").message,
        "No module named 'nosuchmodule'"
    );
    assert_eq!(
        err("from time import nothing").message,
        "cannot import name 'nothing' from 'time'"
    );
    assert_eq!(err("raise ValueError('bad')").traceback, "Traceback (most recent call last):\n  File \"main.py\", line 1, in <module>\n    raise ValueError('bad')\nValueError: bad\n");
    assert_eq!(err("def f(): f()\nf()").kind, "RecursionError");
}

#[test]
fn name_error_suggestion() {
    let e = err("import time\ntime.sleeep(1)\n");
    assert_eq!(e.kind, "AttributeError");
    assert!(
        e.traceback.contains("Did you mean: 'sleep'?"),
        "{}",
        e.traceback
    );
    let e = err("counter = 1\nprint(countr)\n");
    assert!(
        e.traceback
            .ends_with("NameError: name 'countr' is not defined. Did you mean: 'counter'?\n"),
        "{}",
        e.traceback
    );
}

#[test]
fn syntax_errors() {
    use minipy::check_syntax;
    let cases: &[(&str, &str, &str, u32)] = &[
        ("x = = 3\n", "SyntaxError", "invalid syntax", 1),
        ("if x\n    pass\n", "SyntaxError", "expected ':'", 1),
        ("def f()\n    pass\n", "SyntaxError", "expected ':'", 1),
        ("while True print(1)\n", "SyntaxError", "expected ':'", 1),
        (
            "x = 1\n  y = 2\n",
            "IndentationError",
            "unexpected indent",
            2,
        ),
        (
            "if True:\nprint(1)\n",
            "IndentationError",
            "expected an indented block after 'if' statement on line 1",
            2,
        ),
        (
            "def f():\nx = 1\n",
            "IndentationError",
            "expected an indented block after function definition on line 1",
            2,
        ),
        (
            "if True:\n        x = 1\n    y = 2\n",
            "IndentationError",
            "unindent does not match any outer indentation level",
            3,
        ),
        ("print('hi'\n", "SyntaxError", "'(' was never closed", 1),
        (
            "x = (1, 2\ny = 3\n",
            "SyntaxError",
            "'(' was never closed",
            1,
        ),
        (
            "print('abc)\n",
            "SyntaxError",
            "unterminated string literal (detected at line 1)",
            1,
        ),
        ("x = 1)\n", "SyntaxError", "unmatched ')'", 1),
        (
            "print 'hello'\n",
            "SyntaxError",
            "Missing parentheses in call to 'print'. Did you mean print(...)?",
            1,
        ),
        (
            "if x = 3:\n    pass\n",
            "SyntaxError",
            "invalid syntax. Maybe you meant '==' or ':=' instead of '='?",
            1,
        ),
        (
            "5 = x\n",
            "SyntaxError",
            "cannot assign to literal here. Maybe you meant '==' instead of '='?",
            1,
        ),
        (
            "print('a' 'b' x)\n",
            "SyntaxError",
            "invalid syntax. Perhaps you forgot a comma?",
            1,
        ),
        (
            "foo(1 2)\n",
            "SyntaxError",
            "invalid syntax. Perhaps you forgot a comma?",
            1,
        ),
        ("else:\n    pass\n", "SyntaxError", "invalid syntax", 1),
        ("x = [1, 2\n", "SyntaxError", "'[' was never closed", 1),
        (
            "@decorator\ndef f(): pass\n",
            "NotSupported",
            "Decorators (@...) are not supported in this simulator yet",
            1,
        ),
    ];
    for (src, kind, msg, line) in cases {
        match check_syntax(src) {
            Err(e) => {
                assert_eq!(
                    (e.kind.as_str(), e.message.as_str(), e.line),
                    (*kind, *msg, *line),
                    "source: {:?}",
                    src
                );
            }
            Ok(()) => panic!("expected a syntax error for {:?}", src),
        }
    }
    assert!(check_syntax("x = 1\nfor i in range(3):\n    print(i)\n").is_ok());
    let e = err("x = = 3\n");
    assert_eq!(
        e.traceback,
        "  File \"main.py\", line 1\n    x = = 3\nSyntaxError: invalid syntax\n"
    );
}

#[test]
fn modules() {
    assert_eq!(p("import math\nprint(math.pi, math.floor(2.7), math.ceil(2.1), math.sqrt(16), round(math.sin(math.pi/2), 3), math.hypot(3,4), math.degrees(math.pi), math.log(math.e), math.gcd(12, 18), math.factorial(5), math.isclose(0.1+0.2, 0.3))"), "3.141592653589793 2 3 4.0 1.0 5.0 180.0 1.0 6 120 True\n");
    assert_eq!(p("import colorsys\nprint(colorsys.hsv_to_rgb(0, 1, 1), colorsys.hsv_to_rgb(0.5, 1, 1), colorsys.rgb_to_hsv(1, 0, 0))"), "(1.0, 0.0, 0.0) (0.0, 1.0, 1.0) (0.0, 1.0, 1.0)\n");
    assert_eq!(p("import random\nrandom.seed(1)\na = [random.randint(1, 6) for _ in range(50)]\nprint(min(a) >= 1, max(a) <= 6, 0 <= random.random() < 1, 2 <= random.uniform(2, 3) <= 3, random.choice([7]), len(random.sample(range(10), 3)))\nl = [1,2,3]\nrandom.shuffle(l)\nprint(sorted(l))"), "True True True True 7 3\n[1, 2, 3]\n");
    assert_eq!(p("import random\nrandom.seed(5)\nx = random.random()\nrandom.seed(5)\nprint(x == random.random())"), "True\n");
    assert_eq!(p("import time\nt0 = time.time()\ntime.sleep(2)\nt1 = time.time()\nprint(round(t1 - t0, 1), time.monotonic() >= 2)"), "2.0 True\n");
    assert_eq!(p("from time import sleep, strftime\nprint(len(strftime('%H:%M:%S')), len(strftime('%Y-%m-%d')))"), "8 10\n");
    assert_eq!(p("import datetime\nn = datetime.datetime.now()\nprint(0 <= n.hour < 24, n.year > 2000, len(n.strftime('%H:%M')))\nfrom datetime import datetime\nprint(datetime.now().minute < 60)"), "True True 5\nTrue\n");
    assert_eq!(
        p("import sys\nsys.stdout.write('hi\\n')\nprint('e', file=sys.stderr)\nprint(sys.argv)"),
        "hi\n['main.py']\n"
    );
    assert_eq!(p("import RPi.GPIO as GPIO\nprint(GPIO.BCM, GPIO.OUT, GPIO.HIGH, GPIO.PUD_UP)\nfrom RPi import GPIO as G2\nprint(G2.IN)"), "11 0 1 22\n1\n");
}

#[test]
fn tone_helpers() {
    assert_eq!(p("from gpiozero.tones import Tone\nt = Tone('A4')\nprint(t.frequency, t.midi, t.note, Tone(60).note, Tone(midi=69).frequency, round(Tone.from_note('C4').frequency, 2), Tone(frequency=440).up(12).note)"), "440.0 69 A4 C4 440.0 261.63 A5\n");
}

#[test]
fn gpiozero_semantics() {
    use minipy::mock::MockHardware;
    // LED active_low
    let mut hw = MockHardware::with_stop_at(10.0);
    minipy::run_program("from gpiozero import LED\nl = LED(17, active_high=False, initial_value=True)\nl.off()\nl.on()\nprint(l.is_lit, l.value)\n", "main.py", &mut hw);
    assert_eq!(hw.stdout, "True 1\n");
    assert_eq!(hw.setups[0].3, Some(false));
    assert_eq!(
        hw.writes_for(17).iter().map(|w| w.1).collect::<Vec<_>>(),
        vec![true, false]
    );
    // Button pull modes
    let mut hw = MockHardware::with_stop_at(10.0);
    minipy::run_program("from gpiozero import Button\nb = Button(2)\nc = Button(3, pull_up=False)\nprint(b.is_pressed, c.is_pressed, b.value)\n", "main.py", &mut hw);
    assert_eq!(hw.stdout, "False False 0\n");
    assert_eq!(hw.setups[0].2, minipy::Pull::Up);
    assert_eq!(hw.setups[1].2, minipy::Pull::Down);
    // press
    let mut hw = MockHardware::with_stop_at(10.0);
    hw.set_input(2, false, 1.0);
    hw.set_input(3, true, 1.0);
    minipy::run_program("from gpiozero import Button\nimport time\nb = Button(2)\nc = Button(3, pull_up=False)\ntime.sleep(2)\nprint(b.is_pressed, c.is_pressed, b.value)\nprint(b.wait_for_press(timeout=1), b.wait_for_release(timeout=1))\n", "main.py", &mut hw);
    assert_eq!(hw.stdout, "True True 1\nTrue False\n");
    // PWMLED value range
    let e = err("from gpiozero import PWMLED\nPWMLED(17).value = 2\n");
    assert_eq!(e.kind, "OutputDeviceBadValue");
    // callbacks with the device as argument
    let mut hw = MockHardware::with_stop_at(3.0);
    hw.set_input(2, false, 1.0);
    minipy::run_program("from gpiozero import Button\nfrom signal import pause\nb = Button(2)\ndef f(btn):\n    print('pressed', btn.is_pressed)\nb.when_pressed = f\npause()\n", "main.py", &mut hw);
    assert_eq!(hw.stdout, "pressed True\n");
}

#[test]
fn deep_recursion_is_an_error_not_a_crash() {
    let e = err("def f(n):\n    return f(n + 1) + 1\nf(0)\n");
    assert_eq!(e.kind, "RecursionError");
    assert_eq!(e.message, "maximum recursion depth exceeded");
    assert_eq!(
        p("def f(n):\n    return 0 if n == 0 else 1 + f(n - 1)\nprint(f(300))"),
        "300\n"
    );
}

#[test]
fn performance_smoke() {
    let t = std::time::Instant::now();
    assert_eq!(
        p("total = 0\nfor i in range(1000000):\n    total += i * 2\nprint(total)"),
        "999999000000\n"
    );
    assert!(t.elapsed().as_secs_f64() < 10.0, "slow: {:?}", t.elapsed());
}

#[test]
fn placement_errors() {
    use minipy::check_syntax;
    for (src, msg) in [
        ("break\n", "'break' outside loop"),
        ("continue\n", "'continue' not properly in loop"),
        ("return 5\n", "'return' outside function"),
        ("def f():\n    break\n", "'break' outside loop"),
        (
            "for i in range(3):\n    def g():\n        continue\n",
            "'continue' not properly in loop",
        ),
    ] {
        assert_eq!(check_syntax(src).unwrap_err().message, msg, "{}", src);
    }
    assert!(check_syntax(
        "for i in range(2):\n    if i:\n        break\n    else:\n        continue\n"
    )
    .is_ok());
}

#[test]
fn memory_guards() {
    assert_eq!(err("x = 'a' * 10**12").kind, "MemoryError");
    assert_eq!(err("x = [0] * 10**10").kind, "MemoryError");
    assert_eq!(err("x = list(range(10**10))").kind, "MemoryError");
    assert_eq!(err("print(f'{1:99999999999}')").kind, "ValueError");
}

#[test]
fn recursion_through_comprehensions_and_callbacks() {
    let e = err("class A:\n    def m(self, n):\n        return [self.m(n + 1) for _ in range(1)][0] + sorted([n], key=lambda v: self.m(n + 1))[0]\nA().m(0)\n");
    assert_eq!(e.kind, "RecursionError");
    let e = err("def f(n):\n    try:\n        x = {'a': [f(n+1) for _ in (1,)]}\n    finally:\n        pass\nf(0)\n");
    assert_eq!(e.kind, "RecursionError");
}

// ---------------------------------------------------------------- regressions (review fixes)

#[test]
fn windows_files_bom_and_line_endings() {
    assert_eq!(p("\u{feff}print('bom')"), "bom\n");
    assert_eq!(p("s = 'a\\\r\nb'\r\nprint(s)\r\n"), "ab\n");
    assert_eq!(p("x = 1\rif x:\r    print('cr')\r"), "cr\n");
    let e = err("x = 1\r\ny = (\r\n");
    assert_eq!(e.kind, "SyntaxError");
    let e = err("\u{feff}x = 1\r\nprint(y)\r\n");
    assert_eq!((e.kind.as_str(), e.line), ("NameError", 2));
    assert!(e.traceback.contains("print(y)"), "{}", e.traceback);
}

#[test]
fn self_referencing_containers_print_with_ellipsis() {
    assert_eq!(p("l = [1]\nl.append(l)\nprint(l, repr(l), str([l]))"), "[1, [...]] [1, [...]] [[1, [...]]]\n");
    assert_eq!(p("d = {}\nd['me'] = d\nprint(d)"), "{'me': {...}}\n");
    assert_eq!(p("a = []\na.append(a)\nb = []\nb.append(b)\nprint(a == b, a == a)"), "False True\n");
    assert_eq!(p("print({1, 2}, set(), [{3}])"), "{1, 2} set() [{3}]\n");
}

#[test]
fn int_parsing_never_panics() {
    assert_eq!(err("int('5', 1)").kind, "ValueError");
    assert_eq!(err("int('5', 99)").kind, "ValueError");
    assert_eq!(err("int('--5')").kind, "ValueError");
    assert_eq!(err("int('0x-5', 16)").kind, "ValueError");
    assert_eq!(p("print(int('-9223372036854775808'), int('+7'), int('z', 36), int('0b11', 0))"), "-9223372036854775808 7 35 3\n");
}

#[test]
fn integer_edge_cases() {
    assert_eq!(p("x = -9223372036854775807 - 1\nprint(x << 0, x >> 1, -1 << 62, 1 << 62)"), "-9223372036854775808 -4611686018427387904 -4611686018427387904 4611686018427387904\n");
    assert_eq!(err("print(3 << 62)").kind, "OverflowError");
    assert_eq!(p("print((-1) ** (2**40), (-1) ** (2**40 + 1), 1 ** (10**18), 0 ** (10**12))"), "1 -1 1 0\n");
    assert_eq!(p("print(1 // 0.1, -7.5 // 2, 7.5 // -2, -5 // float('inf'), divmod(1, 0.1), divmod(True, 2), divmod(-7, 2.0))"), "9.0 -4.0 -4.0 -1.0 (9.0, 0.09999999999999995) (0, 1) (-4.0, 1.0)\n");
    assert_eq!(p("print(round(123456789012345678, -1), round(25, -1), round(35, -1), round(-25, -1), round(5, -100))"), "123456789012345680 20 40 -20 0\n");
    assert_eq!(err("print(round(1e300))").kind, "OverflowError");
    assert_eq!(err("import math\nprint(math.floor(1e300))").kind, "OverflowError");
    assert_eq!(p("print(2**53 + 1 == float(2**53 + 1), 2**53 == float(2**53), 1 == 1.0)"), "False True True\n");
}

#[test]
fn range_edge_cases() {
    assert_eq!(p("r = range(10**18)[::2]\nprint(r, len(r), r[-1])"), "range(0, 1000000000000000000, 2) 500000000000000000 999999999999999998\n");
    assert_eq!(p("print(list(range(10)[2:8:3]), list(range(10)[::-3]), range(10)[::-1])"), "[2, 5] [9, 6, 3, 0] range(9, -1, -1)\n");
    assert_eq!(p("print(len(range(-9223372036854775807 - 1, 9223372036854775807)) > 0)"), "True\n");
    assert_eq!(p("print(9223372036854775806 in range(-9223372036854775807 - 1, 9223372036854775807), 3.0 in range(5), 3.5 in range(5))"), "True True False\n");
    assert_eq!(p("print([1, 2, 3][1::9223372036854775807], 'abcdef'[3::-9223372036854775807])"), "[2] d\n");
}

#[test]
fn bytes_operations() {
    assert_eq!(p("print(b'a' + b'b', b'ab' * 2, b'ab' in b'xaby', 97 in b'ab')"), "b'ab' b'abab' True True\n");
    assert_eq!(err("print(256 in b'ab')").kind, "ValueError");
    assert_eq!(err("print(len(bytes(10**12)))").kind, "MemoryError");
    assert_eq!(err("import struct\nstruct.pack('99999999999x')").kind, "ValueError");
}

#[test]
fn exception_init_via_super_and_cause() {
    assert_eq!(p("class E(Exception):\n    def __init__(self, m):\n        super().__init__(m)\n        self.m = m\ntry:\n    raise E('boom')\nexcept E as e:\n    print(e, e.m, e.args, repr(e))"), "boom boom ('boom',) E('boom')\n");
    assert_eq!(p("class A:\n    def __init__(self):\n        super().__init__()\n        self.x = 1\nprint(A().x)"), "1\n");
    assert_eq!(p("try:\n    raise ValueError('a') from KeyError('b')\nexcept ValueError as e:\n    print(repr(e.__cause__))\ntry:\n    1/0\nexcept ZeroDivisionError as e:\n    print(e.__cause__)"), "KeyError('b')\nNone\n");
}

#[test]
fn format_guards() {
    assert_eq!(err("print('%1000000000000d' % 1)").kind, "ValueError");
    assert_eq!(err("print('%.1000000000000f' % 1.0)").kind, "ValueError");
    assert_eq!(err("print('%c' % 1114112)").kind, "OverflowError");
    assert_eq!(err("print('{:c}'.format(-1))").kind, "OverflowError");
}

#[test]
fn doubling_loops_raise_memory_error() {
    for src in [
        "s = 'a'\nwhile True:\n    s = s + s",
        "s = 'a'\nwhile True:\n    s += s",
        "s = 'a'\nwhile True:\n    s = f'{s}{s}'",
        "s = 'a'\nwhile True:\n    s = s.replace('a', 'aa')",
        "s = 'a'\nwhile True:\n    s = ''.join([s, s])",
        "s = 'a'\nwhile True:\n    s = '%s%s' % (s, s)",
        "s = 'a'\nwhile True:\n    s = '{}{}'.format(s, s)",
        "l = [1]\nwhile True:\n    l = l + l",
        "l = [1]\nwhile True:\n    l += l",
        "l = [1]\nwhile True:\n    l.extend(l)",
        "t = (1,)\nwhile True:\n    t = t + t",
        "b = b'a'\nwhile True:\n    b = b + b",
    ] {
        assert_eq!(err(src).kind, "MemoryError", "{}", src);
    }
}

#[test]
fn dict_and_set_removal_keeps_order() {
    assert_eq!(
        p("d = {i: i for i in range(100)}\nfor i in range(0, 100, 3):\n    del d[i]\nd[0] = 'z'\nd[50] = 'q'\nprint(len(d), list(d)[:4], list(d)[-3:], d[50], 3 in d, 0 in d)"),
        "67 [1, 2, 4, 5] [97, 98, 0] q False True\n"
    );
    assert_eq!(p("d = {1: 'a', 2: 'b', 3: 'c'}\nprint(d.popitem(), d.popitem(), d)\nd[9] = 'x'\nprint(d, list(d.items()))"), "(3, 'c') (2, 'b') {1: 'a'}\n{1: 'a', 9: 'x'} [(1, 'a'), (9, 'x')]\n");
    assert_eq!(p("s = set(range(50))\nfor i in range(49):\n    s.remove(i)\nprint(s, len(s))\ns.add(7)\nprint(s.pop(), s)"), "{49} 1\n49 {7}\n");
    assert_eq!(p("d = {'a': 1, 'b': 2}\ndel d['a']\nd['a'] = 3\nprint(d, d == {'a': 3, 'b': 2})\nd.clear()\nd['x'] = 1\nprint(d)"), "{'b': 2, 'a': 3} True\n{'x': 1}\n");
}

#[test]
fn very_deep_nesting_is_freed_without_stack_overflow() {
    assert_eq!(
        p("l = []\nfor i in range(1500000):\n    l = [l]\nl = None\nd = {}\nfor i in range(1500000):\n    d = {'k': d, 't': (d,)}\nprint('ok')"),
        "ok\n"
    );
}

#[test]
fn non_finite_frequencies_are_rejected() {
    assert_eq!(err("from gpiozero import TonalBuzzer\nb = TonalBuzzer(17)\nb.play(float('nan'))").kind, "ValueError");
    assert_eq!(err("from gpiozero import PWMLED\nl = PWMLED(17, frequency=float('nan'))").kind, "ValueError");
    assert_eq!(err("import RPi.GPIO as G\nG.setmode(G.BCM)\nG.setup(18, G.OUT)\np = G.PWM(18, float('inf'))").kind, "ValueError");
    assert_eq!(err("import RPi.GPIO as G\nG.setmode(G.BCM)\nG.setup(18, G.OUT)\np = G.PWM(18, 50)\np.start(5)\np.ChangeFrequency(float('nan'))").kind, "ValueError");
}
