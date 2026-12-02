set pagination off
set confirm off
set startup-with-shell off
python
import gdb
import os

test = os.environ["RC_WIRE_OBSERVATION"]
changes = []
fault_seen = []
maximum = (1 << 64) - 1
exit_status = []

class HeaderWatch(gdb.Breakpoint):
    def __init__(self, address):
        self.word = "*(unsigned long long*)%d" % address
        super().__init__(self.word, type=gdb.BP_WATCHPOINT, wp_class=gdb.WP_WRITE, internal=True)

    def stop(self):
        current = int(gdb.parse_and_eval(self.word))
        if test == "overflow" and fault_seen and current == 2 and changes[-1] == 2:
            return False
        changes.append(current)
        gdb.write("COUNT %d\n" % current)
        if current == 0:
            self.enabled = False
        elif test == "overflow" and len(changes) == 2 and current == 2:
            gdb.execute("set variable %s = %dULL" % (self.word, maximum))
            gdb.write("FIXTURE saturated at second Retain; previous real count 2\n")
        return False

class Allocation(gdb.Breakpoint):
    def stop(self):
        if int(gdb.parse_and_eval("representation")) != 1 or int(gdb.parse_and_eval("event")) != 0:
            return False
        address = int(gdb.parse_and_eval("pending_header"))
        assert address
        global watch
        watch = HeaderWatch(address)
        return False

class SaturationFault(gdb.Breakpoint):
    def stop(self):
        reason, site = (int(gdb.parse_and_eval(register)) for register in ("$esi", "$rdx"))
        current = int(gdb.parse_and_eval(watch.word))
        assert reason == 100 and site == 6 and current == maximum, (reason, site, current)
        fault_seen.append((reason, site, current))
        gdb.write("SATURATION reason=%d site=%d count=%d acquired=0\n" % (reason, site, current))
        gdb.execute("set variable %s = 2ULL" % watch.word)
        gdb.write("FIXTURE restored count 2 before verified Fault cleanup\n")
        return False

def on_exit(event):
    exit_status.append(event.exit_code)

gdb.events.exited.connect(on_exit)
Allocation("__wrap_nyash.observe.object_storage_event_v1", internal=True)
if test == "overflow":
    SaturationFault("nyash.fault.record_static_v1", internal=True)
gdb.execute("run")
expected = {
    "issued": ([1, 2, 3, 2, 1, 0], [], 30),
    "one-share": ([1, 2, 1, 0], [], 30),
    "nullable": ([], [], 30),
    "overflow": ([1, 2, 1, 0], [(100, 6, maximum)], 70),
}
assert (changes, fault_seen, exit_status[0]) == expected[test], (changes, fault_seen, exit_status)
gdb.write("OBSERVATION PASS %s\n" % test)
end
