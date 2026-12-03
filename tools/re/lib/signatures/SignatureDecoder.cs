// A masked signature, and what the Iced decoder says about the code it is made from.
using System;
using System.Collections.Generic;
using System.IO;
using System.Text;
using Iced.Intel;
using Decoder = Iced.Intel.Decoder;

namespace EdgePlus.Re {
  public sealed class MaskedSignature {
    public const byte Keep = 0xFF;
    public const byte Wildcard = 0x00;

    public readonly byte[] Pattern;
    public readonly byte[] Mask;  // Keep = the byte must match, Wildcard = any byte

    public MaskedSignature(byte[] pattern, byte[] mask) {
      Pattern = pattern;
      Mask = mask;
    }

    public int Length {
      get { return Pattern.Length; }
    }

    // "48 8B ?? 05 ...": the form signatures.g.h stores and signature.h parses.
    public string Text() {
      var parts = new string[Pattern.Length];
      for (int index = 0; index < Pattern.Length; index++) {
        parts[index] = Mask[index] == Wildcard ? "??" : Pattern[index].ToString("X2");
      }
      return string.Join(" ", parts);
    }

    // The first of the longest runs of bytes that must match: what a scan looks for.
    public void LongestLiteralRun(out int bestStart, out int bestLength) {
      bestStart = 0;
      bestLength = 0;
      int start = -1;
      for (int index = 0; index < Mask.Length; index++) {
        if (Mask[index] == Wildcard) {
          start = -1;
          continue;
        }
        if (start < 0) {
          start = index;
        }
        int length = index - start + 1;
        if (length > bestLength) {
          bestStart = start;
          bestLength = length;
        }
      }
    }

    public MaskedSignature Prefix(int length) {
      int kept = Math.Min(length, Pattern.Length);
      var pattern = new byte[kept];
      var mask = new byte[kept];
      Array.Copy(Pattern, pattern, kept);
      Array.Copy(Mask, mask, kept);
      return new MaskedSignature(pattern, mask);
    }
  }

  // What the Iced decoder says about the opening of a piece of code.
  public static class SignatureDecoder {
    public const int MinimumLiteralRun = 4;
    const int DisplacementSize = 4;
    const int BitnessOf64 = 64;
    // Bytes decoded past a limit, so the instruction that crosses it is whole.
    public const int InstructionSlack = 16;

    // One decoded instruction and where its displacement and immediate sit in it
    // (Iced hands those out only from the decoder that just decoded it).
    sealed class Decoded {
      public Instruction Instruction;
      public ConstantOffsets Offsets;
    }

    // Every instruction of the first `length` bytes of `code` (decoded at address 0)
    // up to the first that does not decode or is cut off.
    static IEnumerable<Decoded> Decode(byte[] code, int length) {
      int usable = Math.Min(length, code.Length);
      var bytes = new byte[usable];
      Array.Copy(code, bytes, usable);
      Decoder decoder = Decoder.Create(BitnessOf64, new ByteArrayCodeReader(bytes), 0);
      while (decoder.IP < (ulong)usable) {
        decoder.Decode(out Instruction instruction);
        if (instruction.IsInvalid) {
          yield break;
        }
        yield return new Decoded { Instruction = instruction, Offsets = decoder.GetConstantOffsets(instruction) };
      }
    }

    static bool HasNearBranchOperand(in Instruction instruction) {
      for (int index = 0; index < instruction.OpCount; index++) {
        OpKind kind = instruction.GetOpKind(index);
        bool isNearBranch = kind == OpKind.NearBranch16 || kind == OpKind.NearBranch32 || kind == OpKind.NearBranch64;
        if (isNearBranch) {
          return true;
        }
      }
      return false;
    }

    // The (offset, length) byte ranges of one instruction that a rebuild may move.
    static List<KeyValuePair<int, int>> Wildcards(Decoded decoded, SignatureLevel level) {
      var ranges = new List<KeyValuePair<int, int>>();
      Instruction instruction = decoded.Instruction;
      ConstantOffsets offsets = decoded.Offsets;
      if (instruction.IsIPRelativeMemoryOperand) {
        ranges.Add(new KeyValuePair<int, int>(offsets.DisplacementOffset, DisplacementSize));
      } else {
        // Iced reports a branch's displacement as its immediate, as capstone does.
        bool isRelativeBranch32 = HasNearBranchOperand(instruction) && offsets.ImmediateSize == DisplacementSize;
        if (isRelativeBranch32) {
          ranges.Add(new KeyValuePair<int, int>(offsets.ImmediateOffset, DisplacementSize));
        }
      }
      bool isTolerantOfEveryConstant = level >= SignatureLevel.Tolerant && ranges.Count == 0;
      if (isTolerantOfEveryConstant) {
        if (offsets.HasDisplacement) {
          ranges.Add(new KeyValuePair<int, int>(offsets.DisplacementOffset, offsets.DisplacementSize));
        }
        if (offsets.ImmediateSize >= DisplacementSize) {
          ranges.Add(new KeyValuePair<int, int>(offsets.ImmediateOffset, offsets.ImmediateSize));
        }
      }
      return ranges;
    }

    // How many bytes of `code` to keep as its opening: up to `limit`, but ending at
    // the first return or jump, since what follows belongs to the next function.
    public static int OpeningLength(byte[] code, int limit) {
      int length = 0;
      foreach (Decoded decoded in Decode(code, limit + InstructionSlack)) {
        Instruction instruction = decoded.Instruction;
        if (length >= limit) {
          break;
        }
        length += instruction.Length;
        bool isEndOfFlow = instruction.FlowControl == FlowControl.Return || instruction.Mnemonic == Mnemonic.Jmp;
        if (isEndOfFlow) {
          break;
        }
      }
      return length;
    }

    // The first instructions of `code`, up to maximumLength bytes, with the moving
    // bytes wildcarded; null when the opening does not decode.
    public static MaskedSignature MaskedBytes(byte[] code, SignatureLevel level, int maximumLength) {
      var pattern = new List<byte>();
      var mask = new List<byte>();
      foreach (Decoded decoded in Decode(code, maximumLength + InstructionSlack)) {
        Instruction instruction = decoded.Instruction;
        if (pattern.Count >= maximumLength) {
          break;
        }
        int start = (int)instruction.IP;
        var keep = new byte[instruction.Length];
        for (int index = 0; index < keep.Length; index++) {
          keep[index] = MaskedSignature.Keep;
        }
        foreach (KeyValuePair<int, int> range in Wildcards(decoded, level)) {
          int rangeEnd = Math.Min(range.Key + range.Value, keep.Length);
          for (int index = range.Key; index < rangeEnd; index++) {
            keep[index] = MaskedSignature.Wildcard;
          }
        }
        for (int index = 0; index < keep.Length; index++) {
          pattern.Add(code[start + index]);
          mask.Add(keep[index]);
        }
      }
      if (pattern.Count < MinimumLiteralRun) {
        return null;
      }
      return new MaskedSignature(pattern.ToArray(), mask.ToArray());
    }

    // Where in a whole function's `code` the bytes a rebuild moves sit (the strict
    // mask: rel32 branch targets and RIP-relative displacements), as the offset of
    // each 4-byte field. Decoding stops at the first byte that is not an
    // instruction; what follows stays literal, on both sides of the comparison.
    public static List<int> BodyMaskOffsets(byte[] code) {
      var offsets = new List<int>();
      foreach (Decoded decoded in Decode(code, code.Length)) {
        int start = (int)decoded.Instruction.IP;
        foreach (KeyValuePair<int, int> range in Wildcards(decoded, SignatureLevel.RelocationAware)) {
          bool isWithinCode = start + range.Key + range.Value <= code.Length;
          if (isWithinCode) {
            offsets.Add(start + range.Key);
          }
        }
      }
      return offsets;
    }

    const ulong FnvOffsetBasis = 14695981039346656037UL;
    const ulong FnvPrime = 1099511628211UL;

    // FNV-1a over `code` with the bytes at each mask offset (4 each) taken as
    // zero: the fingerprint resolve.h computes the same way over the running build.
    public static ulong BodyHash(byte[] code, List<int> maskOffsets) {
      var masked = (byte[])code.Clone();
      foreach (int offset in maskOffsets) {
        for (int index = 0; index < DisplacementSize; index++) {
          masked[offset + index] = 0;
        }
      }
      ulong hash = FnvOffsetBasis;
      foreach (byte value in masked) {
        hash ^= value;
        hash *= FnvPrime;
      }
      return hash;
    }

    // The offset of the first instruction of `code` that starts at or after
    // `wanted`; -1 when the code runs out (or stops decoding) before one does.
    public static int InstructionAtOrAfter(byte[] code, int wanted) {
      foreach (Decoded decoded in Decode(code, code.Length)) {
        Instruction instruction = decoded.Instruction;
        int position = (int)instruction.IP;
        if (position >= wanted) {
          return position;
        }
      }
      return -1;
    }
  }
}
