// Checks `DecodeBitMasksBySize` against `DecodeBitMasks` on every input Arm's
// definition accepts.

// A path the architecture leaves undefined.
type UndefinedException of exception {-};

// What one definition decodes an input to.
//
// The masks are widened to 64 bits, so that one record serves both widths.
type Outcome of record {
    undefined : boolean,
    wmask : bits(64),
    tmask : bits(64)
};

// One of the two definitions.
type Definition of enumeration {
    Definition_Original,
    Definition_Alternative
};

// Decode an input with one of the definitions.
func Decode(definition : Definition, m : integer{32, 64}, immN : bit, imms : bits(6),
            immr : bits(6), immediate : boolean) => Outcome
begin
    var wmask : bits(m);
    var tmask : bits(m);
    try
        case definition of
            when Definition_Original =>
                (wmask, tmask) = DecodeBitMasks{m}(immN, imms, immr, immediate);
            when Definition_Alternative =>
                (wmask, tmask) = DecodeBitMasksBySize{m}(immN, imms, immr, immediate);
        end;
    catch
        when UndefinedException =>
            return Outcome{undefined = TRUE, wmask = Zeros{64}, tmask = Zeros{64}};
    end;
    return Outcome{undefined = FALSE, wmask = ZeroExtend{64}(wmask),
                   tmask = ZeroExtend{64}(tmask)};
end;

// Reports whether two outcomes are the same.
func Same(a : Outcome, b : Outcome) => boolean
begin
    return a.undefined == b.undefined && a.wmask == b.wmask && a.tmask == b.tmask;
end;

// Compares the two definitions on every input at one width.
//
// Prints each input they differ on, then the number compared and the number
// undefined. Returns how many inputs they differ on.
func CheckWidth(m : integer{32, 64}) => integer
begin
    // Try a 64-bit element only at 64 bits.
    //
    // Arm's definition asserts that the element fits `M`, and a failed
    // assertion stops the interpreter.
    let immN_max : integer{0, 1} = if m == 64 then 1 else 0;

    // Compare the definitions on every input.
    var compared : integer = 0;
    var differ : integer = 0;
    var undefined : integer = 0;
    for n = 0 to immN_max do
        for s = 0 to 63 do
            for r = 0 to 63 do
                for i = 0 to 1 do
                    // Decode the input both ways.
                    let immN : bit = n[0:0];
                    let imms : bits(6) = s[5:0];
                    let immr : bits(6) = r[5:0];
                    let immediate : boolean = i == 1;
                    let original = Decode(Definition_Original, m, immN, imms, immr,
                                          immediate);
                    let alternative = Decode(Definition_Alternative, m, immN, imms, immr,
                                             immediate);

                    // Count the input.
                    compared = compared + 1;
                    if original.undefined then
                        undefined = undefined + 1;
                    end;
                    if !Same(original, alternative) then
                        print("differ: M="); print(m);
                        print(" immN="); print(n);
                        print(" imms="); print(s);
                        print(" immr="); print(r);
                        print(" immediate="); println(i);
                        differ = differ + 1;
                    end;
                end;
            end;
        end;
    end;

    // Report the counts.
    print("M="); print(m);
    print(" compared="); print(compared);
    print(" undefined="); println(undefined);
    return differ;
end;

func main() => integer
begin
    let differ = CheckWidth(64) + CheckWidth(32);
    return if differ == 0 then 0 else 1;
end;
