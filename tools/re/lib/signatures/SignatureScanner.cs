// The scan of .text for a signature, and the shortest prefix that is unique.
using System;
using System.Collections.Generic;
using System.IO;
using System.Text;
using Iced.Intel;
using Decoder = Iced.Intel.Decoder;

namespace EdgePlus.Re {
  // The shortest prefix of a signature that matches its own code and nothing else
  // but `Ties` (other places matching all of it).
  public sealed class UniquePrefix {
    public MaskedSignature Signature;
    public List<uint> Ties;
  }

  // Finds masked patterns in one image's .text.
  public sealed class SignatureScanner {
    public const int MinimumLength = 16;

    readonly byte[] file;
    readonly uint baseRva;
    readonly long begin;
    readonly long end;

    public SignatureScanner(PeImage image) {
      file = image.File;
      baseRva = image.Text.VirtualAddress;
      begin = image.Text.RawOffset;
      end = (long)image.Text.RawOffset + image.Text.RawSize;
    }

    // Every file offset in .text where the literal run starts, minus runStart: the
    // places the signature could open at, each at or after the start of .text.
    IEnumerable<long> PrefixCandidates(byte[] run, int runStart) {
      long position = begin;
      while (position + run.Length <= end) {
        int found = new ReadOnlySpan<byte>(file, (int)position, (int)(end - position)).IndexOf(run);
        if (found < 0) {
          yield break;
        }
        long start = position + found - runStart;
        position += found + 1;
        if (begin <= start) {
          yield return start;
        }
      }
    }

    // Null when the signature has no literal run long enough to scan for.
    public UniquePrefix ShortestUnique(MaskedSignature signature, uint ownRva) {
      signature.LongestLiteralRun(out int runStart, out int runLength);
      if (runLength < SignatureDecoder.MinimumLiteralRun) {
        return null;
      }
      var run = new byte[runLength];
      Array.Copy(signature.Pattern, runStart, run, 0, runLength);
      int fullLength = signature.Length;
      int required = runStart + runLength;
      var ties = new List<uint>();
      foreach (long start in PrefixCandidates(run, runStart)) {
        uint hit = (uint)(start - begin + baseRva);
        if (hit == ownRva) {
          continue;
        }
        if (start + fullLength > end) {
          continue;
        }
        int firstDifference = FirstDifference(signature, start);
        if (firstDifference < 0) {
          ties.Add(hit);
          continue;
        }
        required = Math.Max(required, firstDifference + 1);
      }
      return new UniquePrefix {
        Signature = signature.Prefix(Math.Max(required, MinimumLength)),
        Ties = ties,
      };
    }

    // The first byte of the signature the file at `start` does not match; -1 when it
    // matches all of it.
    int FirstDifference(MaskedSignature signature, long start) {
      for (int index = 0; index < signature.Length; index++) {
        bool isDifferent = ((file[start + index] ^ signature.Pattern[index]) & signature.Mask[index]) != 0;
        if (isDifferent) {
          return index;
        }
      }
      return -1;
    }

    // The RVAs of every match of the signature in .text, the first `limit` of them
    // (0 = all); none when it has no literal run long enough to scan for.
    public List<uint> FindAll(MaskedSignature signature, int limit) {
      var hits = new List<uint>();
      signature.LongestLiteralRun(out int runStart, out int runLength);
      if (runLength < SignatureDecoder.MinimumLiteralRun) {
        return hits;
      }
      var run = new byte[runLength];
      Array.Copy(signature.Pattern, runStart, run, 0, runLength);
      foreach (long start in PrefixCandidates(run, runStart)) {
        if (start + signature.Length > end) {
          continue;
        }
        if (FirstDifference(signature, start) >= 0) {
          continue;
        }
        hits.Add((uint)(start - begin + baseRva));
        bool isAtLimit = limit > 0 && hits.Count >= limit;
        if (isAtLimit) {
          break;
        }
      }
      return hits;
    }
  }

  // A signature and how it picks one function out of the places it matches: the
  // function is the `Ordinal`-th (by address) of exactly `Total` matches.
  public sealed class Located {
    public MaskedSignature Signature;
    public int Ordinal;
    public int Total;
    public uint FunctionSize;

    public bool IsUnique {
      get { return Total == 1; }
    }

    // The address this signature stands for among `hits`; null unless there are
    // exactly Total of them.
    public uint? Pick(List<uint> hits) {
      if (hits.Count != Total) {
        return null;
      }
      var sorted = new List<uint>(hits);
      sorted.Sort();
      return sorted[Ordinal];
    }
  }

  // A probe of an entry: a located signature `Offset` bytes into the entry's function.
  public sealed class PlacedProbe {
    public int Offset;
    public Located Located;
  }
}
