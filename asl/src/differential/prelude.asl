// Supporting definitions for running differential tests in ASL.

// Where one slot of machine state sits, and what a verdict calls it.
type SlotInfo of record {
    offset : integer{0..SnapshotBytes - 1},
    length : integer{1..SnapshotBytes},
    name : string
};

// How one side of a comparison ended.
type Termination of enumeration {
    Termination_Completed,
    Termination_Exception,
    Termination_Unsupported
};

// Returns the name of a termination.
func TerminationString(t : Termination) => string
begin
    case t of
        when Termination_Completed => return "completed";
        when Termination_Exception => return "exception";
        when Termination_Unsupported => return "unsupported";
    end;
end;

// How one side ended, and the machine state it ended in.
type Side of record {
    termination : Termination,
    state : Snapshot
};

// A path the architecture leaves undefined.
type UndefinedException of exception {-};

// A path outside the target profile, or inside it but not yet modelled.
type UnsupportedException of exception {-};

// Returns the machine to a known state, so that what a comparison installs
// is all that separates one side from the other.
func ResetMachine()
begin
    // Reset registers.
    //
    // Resetting SVE registers also covers SIMD and FP registers, since V
    // registers overlap the Z register file.
    AArch64_ResetGeneralRegisters();
    AArch64_ResetSpecialRegisters();
    ResetSVERegisters();

    // Configure PSTATE.
    //
    // Nothing above touches PSTATE, so the execution state is chosen here
    // rather than left where the interpreter happened to start it. AArch64 at
    // EL0, which selects SP_EL0.
    PSTATE.nRW = '0';
    PSTATE.EL = EL0;
    PSTATE.SP = '0';
end;

// Reports whether the two state snapshots differ in a slot.
func SlotDiffers(a : Snapshot, b : Snapshot, slot : SlotInfo) => boolean
begin
    return a[8 * slot.offset +: 8 * slot.length] != b[8 * slot.offset +: 8 * slot.length];
end;

// Emits a slot's bytes as a JSON array, least significant byte first.
func EmitBytes(s : Snapshot, off : integer, len : integer)
begin
    print("[");
    for j = 0 to len - 1 do
        if j > 0 then
            print(", ");
        end;
        print(UInt{8}(s[8 * (off + j) +: 8]));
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

// Emits what each side left in one slot, as a JSON object.
func EmitDifference(slot : SlotInfo, a : Snapshot, b : Snapshot)
begin
    print("{\"slot\": \""); print(slot.name);
    print("\", \"a\": "); EmitBytes(a, slot.offset, slot.length);
    print(", \"b\": "); EmitBytes(b, slot.offset, slot.length);
    print("}");
end;

// Emits one comparison's verdict as a JSON line.
func EmitVerdict(label : string, a : Side, b : Side)
begin
    print("{\"event\": \"verdict\", \"label\": \""); print(label);
    print("\", \"a\": \""); print(TerminationString(a.termination));
    print("\", \"b\": \""); print(TerminationString(b.termination));
    print("\", \"differences\": [");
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
