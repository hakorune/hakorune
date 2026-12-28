#!/usr/bin/env python3
"""Keep apps/tests/corpus/manifest.json at one row per line.

Without arguments: exit 1 when the file is not in that form. --write rewrites it.
"""
import json
import pathlib
import sys

PATH = pathlib.Path(__file__).resolve().parents[2] / 'apps/tests/corpus/manifest.json'


def render(document):
    head = {key: value for key, value in document.items() if key != 'rows'}
    rows = ',\n'.join('    ' + json.dumps(row, ensure_ascii=False) for row in document['rows'])
    fields = ''.join(f'  {json.dumps(key)}: {json.dumps(value)},\n' for key, value in head.items())
    return '{\n' + fields + '  "rows": [\n' + rows + '\n  ]\n}\n'


def main():
    text = PATH.read_text(encoding='utf-8')
    expected = render(json.loads(text))
    if '--write' in sys.argv[1:]:
        PATH.write_text(expected, encoding='utf-8')
        return 0
    if text != expected:
        print('manifest.json is not one row per line; run with --write', file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    sys.exit(main())
