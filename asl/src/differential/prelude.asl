// Supporting definitions for running differential tests in ASL.

// Where one slot of machine state sits, and what a verdict calls it.
type SlotInfo of record {
    offset : integer,
    length : integer,
    name : string
};

// How one side of a comparison ended.
type Termination of enumeration {
    Termination_Completed,
    Termination_Exception,
    Termination_Unsupported
};

// How one side ended, and the machine state it ended in.
type Side of record {
    termination : Termination,
    state : Snapshot
};

// The architecture's undefined path, which the profile cannot carry out.
type UndefinedException of exception {-};

// A path the profile does not configure, so the reference cannot run it.
type UnsupportedException of exception {-};

// Returns the machine to a known state, so that what a comparison installs
// is all that separates one side from the other.
//
// The rest of PSTATE is out of reach: it is an anonymous collection, so
// there is no type name to write ARBITRARY at.
func ResetMachine()
begin
    AArch64_ResetGeneralRegisters();
    AArch64_ResetSpecialRegisters();
    // V{width}(n) is _Z[[n]], so this covers the SIMD and FP registers too.
    ResetSVERegisters();

    // The state a comparison executes in, stated rather than inherited from
    // fields nobody wrote. AArch64 at EL0, which selects SP_EL0.
    PSTATE.nRW = '0';
    PSTATE.EL = EL0;
    PSTATE.SP = '0';
end;

// The value a snapshot holds at an offset, least significant byte first.
func ValueAt{N}(s : Snapshot, off : integer) => bits(N)
begin
    var v : bits(N);
    for j = 0 to (N DIV 8) - 1 do
        v[8 * j +: 8] = s[[off + j]];
    end;
    return v;
end;

// Reports whether the two sides differ in a slot.
func SlotDiffers(a : Snapshot, b : Snapshot, slot : SlotInfo) => boolean
begin
    for j = 0 to slot.length - 1 do
        if a[[slot.offset + j]] != b[[slot.offset + j]] then
            return TRUE;
        end;
    end;
    return FALSE;
end;

// Emits a slot's bytes as a JSON array, least significant byte first.
//
// Bytes rather than a number, since a slot can be wider than a number the
// reader would hold.
func EmitBytes(s : Snapshot, off : integer, len : integer)
begin
    print("[");
    for j = 0 to len - 1 do
        if j > 0 then
            print(", ");
        end;
        print(UInt{8}(s[[off + j]]));
    end;
    print("]");
end;

// Emits the event opening the stream.
func EmitStart()
begin
    println("{\"event\": \"start\"}");
end;

// Emits the event closing the stream.
func EmitEnd()
begin
    println("{\"event\": \"end\"}");
end;

func EmitTermination(t : Termination)
begin
    case t of
        when Termination_Completed => print("\"completed\"");
        when Termination_Exception => print("\"exception\"");
        when Termination_Unsupported => print("\"unsupported\"");
    end;
end;

// Emits what each side left in one slot, as a JSON object.
func EmitDifference(slot : SlotInfo, a : Snapshot, b : Snapshot)
begin
    print("{\"slot\": \""); print(slot.name);
    print("\", \"a\": "); EmitBytes(a, slot.offset, slot.length);
    print(", \"b\": "); EmitBytes(b, slot.offset, slot.length);
    print("}");
end;

// Emits one comparison's verdict as a JSON line.
//
// A slot the two sides disagree on is reported once, whatever its width.
func EmitVerdict(label : string, a : Side, b : Side)
begin
    print("{\"event\": \"verdict\", \"label\": \""); print(label);
    print("\", \"a\": "); EmitTermination(a.termination);
    print(", \"b\": "); EmitTermination(b.termination);
    print(", \"differences\": [");
    var written : boolean = FALSE;
    for k = 0 to SlotCount - 1 do
        let slot : SlotInfo = SlotAt(k);
        if SlotDiffers(a.state, b.state, slot) then
            if written then
                print(", ");
            end;
            written = TRUE;
            EmitDifference(slot, a.state, b.state);
        end;
    end;
    println("]}");
end;
