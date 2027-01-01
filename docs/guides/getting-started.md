# Getting Started

Status: Active
Scope: build the compiler, then compile and run a first program.

Read [Status](../../README.md#status) in the root README first. The compiler
accepts only a small part of the language so far. The language reference also
describes features that do not compile yet.

## 1. Build the compiler

Follow [Build](../../README.md#build) in the root README. It puts the compiler,
its tools and the runtime into `target/quick`. Linux x86-64 is the supported
host.

## 2. Compile and run

Write `hello.hako`:

```hako
// hello.hako
static box Main {
    main() {
        print("Hello, Hakorune!")
        return 0
    }
}
```

Compile it to an executable, then run the executable:

```bash
target/quick/hakorune --backend mir --emit-exe hello hello.hako
./hello
# Hello, Hakorune!
# Result: 0
```

- There is no direct run. `hakorune hello.hako` without `--emit-exe` stops with
  an error.
- `return 0` becomes the exit code. `return 3` prints `Result: 3` and exits
  with 3.
- Without a `hako.toml`, warnings on stderr say that plugins are disabled.
  Programs that use no plugins can ignore them.

## 3. Variables, loops and strings

```hako
static box Main {
    main() {
        local total = 0
        local i = 1
        loop(i <= 10) {
            total = total + i
            i = i + 1
        }
        print("sum = " + total)          // sum = 55

        local s = "Hakorune"
        print(s.length())                // 8
        print(s.substring(0, 4))         // Hako
        return 0
    }
}
```

## 4. More about loops

The condition can use several variables. `loop(true)` runs until `break`, and
`continue` starts the next round.

```hako
static box Main {
    main() {
        local lo = 0
        local hi = 10
        loop(lo < hi) {
            lo = lo + 1
            hi = hi - 1
        }
        print(lo)                        // 5

        local n = 0
        loop(true) {
            n = n + 1
            if n == 5 {
                break
            }
        }
        print(n)                         // 5
        return 0
    }
}
```

The range loop `loop i in 0..4 { ... }` is part of the language, but it does
not compile yet. Use a counter as in section 3.

## 5. Conditions and arrays

```hako
static box Main {
    main() {
        local n = 7
        if n > 5 {
            print("big")                 // big
        } else {
            print("small")
        }

        local a = [1, 2, 3]
        a.push(4)
        print(a.length())                // 4
        print(a.get(0))                  // 1
        return 0
    }
}
```

## 6. Boxes and how they are shown

```hako
box Point {
    x: i64
    y: i64
    birth(a: i64, b: i64) {
        me.x = a
        me.y = b
    }
    toString() {
        return "a point"
    }
}

static box Main {
    main() {
        local p = new Point(3, 4)
        print(p.x + p.y)                 // 7
        print(p.toString())              // a point
        return 0
    }
}
```

- `birth` runs when `new` makes the box.
- `toString()` is the only special display method. A box without it is shown as
  its name, such as `Point()`. `stringify()` and `str()` are ordinary methods.
- `print(p)` with the box itself does not compile yet. Write
  `print(p.toString())`.
- `local q = p` shares the box: both names mean the same box. Calling a method
  through the second name, as in `q.toString()`, does not compile yet.

## Rules to know first

- A file holds declarations only. Statements go inside `Main.main`
  ([file rule](../reference/language/repl.md#file-mode-a-file-holds-declarations-only)).
- A file without `Main.main` is a library. Other files bring it in with `using`.
  Making an executable from it stops with `[entry/main-missing]`.
- There are no functions outside a box.
- `local` needs an initial value. `local x` alone is refused with
  `[decl/local-initializer-required]`.
- The compiler refuses a program it cannot build yet and names the reason. For
  example, a simple box with integer fields compiles, but many other shapes of
  user boxes do not yet.

## Next

- [Quick reference](../reference/language/quick-reference.md): syntax summary
- [Feature status](../reference/language/status-index.md): what is accepted and what runs
- [Language reference](../reference/language/README.md)
