// Alternatives to Arm's definitions that are friendlier to specialization.
//
// Each is equivalent to the original. The reference and the export both read
// this file, so a test can call each alternative against the original, and an
// override makes the export call the alternative in its place.

// Decode a bitmask immediate in a form friendlier to specialization.
//
// This definition splits by element size, and within each case all bit widths
// are concrete.
func DecodeBitMasksBySize{M}(immN : bit, imms : bits(6), immr : bits(6),
                             immediate : boolean) => (bits(M), bits(M))
begin
    // An element narrower than two bits is undefined.
    if immN::NOT(imms) == '000000x' then Undefined(); end;

    // levels = ZeroExtend{6}(Ones{len}), for len = HighestSetBitNZ(immN::NOT(imms))
    var levels : bits(6);
    if immN == '1' then levels = '111111';
    elsif imms[5] == '0' then levels = '011111';
    elsif imms[4] == '0' then levels = '001111';
    elsif imms[3] == '0' then levels = '000111';
    elsif imms[2] == '0' then levels = '000011';
    else levels = '000001'; end;

    // Arm's DecodeBitMasks notes that "for logical immediates an all-ones
    // value of s is reserved since it would generate a useless all-ones
    // result (many times)".
    if immediate && (imms AND levels) == levels then Undefined(); end;

    let s : integer{} = UInt(imms AND levels);
    let r : integer{} = UInt(immr AND levels);
    let diff : integer{} = s - r;    // Arm's "6-bit subtract with borrow"
    let d : bits(6) = diff[5:0] AND levels;

    // One case per element size.
    var wmask : bits(M);
    var tmask : bits(M);
    if immN == '1' then
        (wmask, tmask) = ElementMasks{M}(64, imms, d, levels, r);
    elsif imms[5] == '0' then
        (wmask, tmask) = ElementMasks{M}(32, imms, d, levels, r);
    elsif imms[4] == '0' then
        (wmask, tmask) = ElementMasks{M}(16, imms, d, levels, r);
    elsif imms[3] == '0' then
        (wmask, tmask) = ElementMasks{M}(8, imms, d, levels, r);
    elsif imms[2] == '0' then
        (wmask, tmask) = ElementMasks{M}(4, imms, d, levels, r);
    else
        (wmask, tmask) = ElementMasks{M}(2, imms, d, levels, r);
    end;
    return (wmask, tmask);
end;

// The masks for an element of `E` bits.
//
// `Ones{s + 1}` is written as a shift of all ones.
func ElementMasks{M}(E : integer{2, 4, 8, 16, 32, 64}, imms : bits(6), d : bits(6),
                     levels : bits(6), r : integer) => (bits(M), bits(M))
begin
    assert M >= E;
    let welem : bits(E) = LSR(Ones{E}, UInt(NOT(imms) AND levels));
    let telem : bits(E) = LSR(Ones{E}, UInt(NOT(d) AND levels));
    return (Replicate{M}(ROR(welem, r)), Replicate{M}(telem));
end;
