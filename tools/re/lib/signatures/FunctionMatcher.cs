// Finds, in one build, the functions that look most like a function of another: a MinHash
// of each function's instruction shapes (what a rebuild leaves alone), so a function that
// moved or had a struct offset change still lands near the top. For porting `offsets.h` to a
// build that has no PDB; a human (or Compare-Function.ps1) verifies the candidates.
using System;
using System.Collections.Generic;
using Iced.Intel;
using Decoder = Iced.Intel.Decoder;

namespace EdgePlus.Re {
  public sealed class FunctionCandidate {
    public uint Rva;
    public uint Size;
    public double Score;
  }

  public sealed class FunctionFingerprint {
    public const int Hashes = 64;
    const int ShingleLength = 3;
    const int SmallImmediate = 0x100;
    const uint ShapeBase = 2654435761u;
    static readonly uint[] Multipliers = MakeHashes(0x9E3779B1u);
    static readonly uint[] Addends = MakeHashes(0x85EBCA6Bu);

    public readonly uint[] Minimum = new uint[Hashes];
    public readonly uint Size;
    public readonly int Instructions;

    static uint[] MakeHashes(uint seed) {
      var values = new uint[Hashes];
      uint state = seed;
      for (int index = 0; index < Hashes; index++) {
        state = state * 1664525u + 1013904223u;
        values[index] = state | 1u;
      }
      return values;
    }

    // Decodes [start, end) of the image; for a leaf with no unwind entry, pass end = 0 and it
    // stops at the first return no forward jump still reaches.
    public FunctionFingerprint(PeImage image, uint start, uint end) {
      int limit = end > start ? (int)(end - start) : 4000;
      byte[] code = image.Read(start, limit);
      var decoder = Decoder.Create(64, new ByteArrayCodeReader(code), start);
      var instruction = new Instruction();
      var tokens = new List<uint>();
      ulong farthestJump = 0;
      int consumed = 0;
      while (decoder.IP < start + (ulong)code.Length) {
        decoder.Decode(out instruction);
        if (instruction.IsInvalid) {
          break;
        }
        consumed += instruction.Length;
        tokens.Add(Token(instruction));
        bool isBranch = instruction.FlowControl == FlowControl.ConditionalBranch || instruction.FlowControl == FlowControl.UnconditionalBranch;
        if (isBranch && instruction.Op0Kind == OpKind.NearBranch64 && instruction.NearBranchTarget > farthestJump && instruction.NearBranchTarget < start + (ulong)limit) {
          farthestJump = instruction.NearBranchTarget;
        }
        bool isEnd = instruction.FlowControl == FlowControl.Return && end == 0 && decoder.IP > farthestJump;
        if (isEnd) {
          break;
        }
      }
      Size = (uint)consumed;
      Instructions = tokens.Count;
      for (int index = 0; index < Hashes; index++) {
        Minimum[index] = uint.MaxValue;
      }
      for (int at = 0; at + ShingleLength <= tokens.Count; at++) {
        uint shingle = 0;
        for (int step = 0; step < ShingleLength; step++) {
          shingle = shingle * ShapeBase + tokens[at + step] + 1;
        }
        for (int index = 0; index < Hashes; index++) {
          uint hashed = shingle * Multipliers[index] + Addends[index];
          hashed ^= hashed >> 15;
          hashed *= 0x2C1B3C6Du;
          hashed ^= hashed >> 12;
          if (hashed < Minimum[index]) {
            Minimum[index] = hashed;
          }
        }
      }
    }

    static uint Token(Instruction instruction) {
      uint token = (uint)instruction.Code;
      bool isBranch = instruction.FlowControl != FlowControl.Next;
      if (!isBranch && instruction.OpCount > 0) {
        for (int operand = 0; operand < instruction.OpCount; operand++) {
          OpKind kind = instruction.GetOpKind(operand);
          bool isImmediate = kind >= OpKind.Immediate8 && kind <= OpKind.Immediate32to64;
          if (isImmediate) {
            ulong value = instruction.GetImmediate(operand);
            if (value < SmallImmediate) {
              token = token * 31 + (uint)value + 7;
            }
          }
        }
      }
      return token;
    }

    public double Similarity(FunctionFingerprint other) {
      int same = 0;
      for (int index = 0; index < Hashes; index++) {
        if (Minimum[index] == other.Minimum[index]) {
          same++;
        }
      }
      return (double)same / Hashes;
    }
  }

  public static class FunctionMatcher {
    // Fingerprints of every function of the image's exception table.
    public static Dictionary<uint, FunctionFingerprint> IndexAll(PeImage image, int minimumSize) {
      var index = new Dictionary<uint, FunctionFingerprint>();
      for (int at = 0; at < image.FunctionStarts.Length; at++) {
        uint start = image.FunctionStarts[at];
        uint end = image.FunctionEnds[at];
        if (end - start < minimumSize || !image.IsCode(start)) {
          continue;
        }
        index[start] = new FunctionFingerprint(image, start, end);
      }
      return index;
    }

    // The `count` functions of `index` most like `query`, among those of similar size.
    public static List<FunctionCandidate> Nearest(Dictionary<uint, FunctionFingerprint> index, FunctionFingerprint query, int count, uint low, uint high) {
      var best = new List<FunctionCandidate>();
      double floor = 0;
      foreach (var pair in index) {
        if (pair.Key < low || pair.Key > high) {
          continue;
        }
        FunctionFingerprint other = pair.Value;
        bool isSimilarSize = other.Size * 10 >= query.Size * 5 && other.Size * 5 <= query.Size * 10 * 2;
        if (!isSimilarSize) {
          continue;
        }
        double score = query.Similarity(other);
        if (best.Count >= count && score <= floor) {
          continue;
        }
        best.Add(new FunctionCandidate { Rva = pair.Key, Size = other.Size, Score = score });
        best.Sort((left, right) => right.Score.CompareTo(left.Score));
        if (best.Count > count) {
          best.RemoveAt(best.Count - 1);
        }
        floor = best[best.Count - 1].Score;
      }
      return best;
    }
  }
}
