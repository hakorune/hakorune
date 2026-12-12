import os
import unittest

from src.llvm_py.llvm_builder import NyashLLVMBuilder


class StrlenFastTestCase(unittest.TestCase):
    def setUp(self):
        os.environ['NYASH_LLVM_FAST'] = '1'

    def tearDown(self):
        os.environ.pop('NYASH_LLVM_FAST', None)


def method_call(dst, receiver, method, args, *, box_name="RuntimeDataBox", certainty="Union"):
    return {
        "op": "mir_call",
        "dst": dst,
        "mir_call": {
            "callee": {
                "type": "Method",
                "box_name": box_name,
                "name": method,
                "receiver": receiver,
                "certainty": certainty,
            },
            "args": args,
        },
    }
