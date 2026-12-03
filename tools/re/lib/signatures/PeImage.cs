// The byte work of the signature table generator (New-SignatureTable.ps1), loaded by
// EdgePlus.Signatures.psm1 with Add-Type next to the Iced decoder: a read-only view of
// msedge.dll on disk, masked signatures of its functions, the scan that grows one
// until nothing else in .text matches it, and the RIP-relative and call references
// into a set of addresses.
//
// msedge.dll's .text holds no base relocation at all (every address in code is
// RIP-relative), so the only bytes of a function that move from build to build are
// the 32-bit displacements of calls, jumps and RIP-relative operands. A signature is
// the function's opening bytes with exactly those wildcarded, grown until nothing
// else in the image matches it. The DLL's scanner (src/edge/resolve/signature.h) matches
// what this writes.
using System;
using System.Collections.Generic;
using System.IO;
using System.Text;
using Iced.Intel;
using Decoder = Iced.Intel.Decoder;

namespace EdgePlus.Re {
  public enum SignatureLevel {
    // Only what a rebuild moves: rel32 branch targets and RIP-relative displacements.
    RelocationAware = 1,
    // Also every memory displacement and 32/64-bit immediate: tolerates a struct that
    // grew a field, at the price of a less specific pattern.
    Tolerant = 2,
  }

  public sealed class PeSection {
    const uint ExecutableFlag = 0x20000000;

    public string Name;
    public uint VirtualAddress;
    public uint VirtualSize;
    public uint RawOffset;
    public uint RawSize;
    public uint Flags;

    public bool IsExecutable {
      get { return (Flags & ExecutableFlag) != 0; }
    }

    public bool Contains(uint rva) {
      return VirtualAddress <= rva && rva < (ulong)VirtualAddress + Math.Min(VirtualSize, RawSize);
    }
  }

  // A PE image on disk, read rather than loaded: RVA -> bytes without laying the
  // whole image out the way the loader does.
  public sealed class PeImage {
    const int PePointerOffset = 0x3C;
    const int SectionCountOffset = 6;
    const int OptionalHeaderSizeOffset = 20;
    const int OptionalHeaderOffset = 24;
    const int DataDirectoriesOffset = 112;
    const int DataDirectorySize = 8;
    const int SectionHeaderSize = 40;
    const int SectionNameLength = 8;
    const int SectionSizesOffset = 8;
    const int SectionFlagsOffset = 36;
    const int ExceptionDirectoryIndex = 3;
    const int RuntimeFunctionSize = 12;
    const string TextSectionName = ".text";

    public readonly string Path;
    public readonly byte[] File;
    public readonly List<PeSection> Sections = new List<PeSection>();
    public readonly PeSection Text;
    // The exception table (.pdata): the image's own list of function entry points and
    // ends, the same on every build and needing no PDB. Sorted by start.
    public readonly uint[] FunctionStarts;
    public readonly uint[] FunctionEnds;
    public readonly HashSet<uint> FunctionStartSet;

    public PeImage(string path) {
      Path = path;
      File = System.IO.File.ReadAllBytes(path);
      int peOffset = BitConverter.ToInt32(File, PePointerOffset);
      int sectionCount = BitConverter.ToUInt16(File, peOffset + SectionCountOffset);
      int optionalSize = BitConverter.ToUInt16(File, peOffset + OptionalHeaderSizeOffset);
      int optional = peOffset + OptionalHeaderOffset;
      int table = optional + optionalSize;
      for (int index = 0; index < sectionCount; index++) {
        int at = table + index * SectionHeaderSize;
        string name = Encoding.ASCII.GetString(File, at, SectionNameLength).TrimEnd('\0');
        Sections.Add(new PeSection {
          Name = name,
          VirtualSize = BitConverter.ToUInt32(File, at + SectionSizesOffset),
          VirtualAddress = BitConverter.ToUInt32(File, at + SectionSizesOffset + 4),
          RawSize = BitConverter.ToUInt32(File, at + SectionSizesOffset + 8),
          RawOffset = BitConverter.ToUInt32(File, at + SectionSizesOffset + 12),
          Flags = BitConverter.ToUInt32(File, at + SectionFlagsOffset),
        });
      }
      Text = Sections.Find(section => section.Name == TextSectionName);
      int exceptionDirectory = optional + DataDirectoriesOffset + ExceptionDirectoryIndex * DataDirectorySize;
      uint exceptionRva = BitConverter.ToUInt32(File, exceptionDirectory);
      uint exceptionSize = BitConverter.ToUInt32(File, exceptionDirectory + 4);
      long exceptionOffset = OffsetOf(exceptionRva);
      int count = (int)(exceptionSize / RuntimeFunctionSize);
      FunctionStarts = new uint[count];
      FunctionEnds = new uint[count];
      for (int index = 0; index < count; index++) {
        int at = (int)exceptionOffset + index * RuntimeFunctionSize;
        FunctionStarts[index] = BitConverter.ToUInt32(File, at);
        FunctionEnds[index] = BitConverter.ToUInt32(File, at + 4);
      }
      FunctionStartSet = new HashSet<uint>(FunctionStarts);
    }

    public PeSection SectionOf(uint rva) {
      return Sections.Find(section => section.Contains(rva));
    }

    public bool IsCode(uint rva) {
      PeSection section = SectionOf(rva);
      return section != null && section.IsExecutable;
    }

    // The file offset of an RVA; -1 when no section's raw data holds it.
    public long OffsetOf(uint rva) {
      PeSection section = SectionOf(rva);
      if (section == null) {
        return -1;
      }
      return (long)section.RawOffset + rva - section.VirtualAddress;
    }

    // Up to `length` bytes at rva, cut at the end of its section's raw data; empty
    // when no section holds it.
    public byte[] Read(uint rva, int length) {
      PeSection section = SectionOf(rva);
      if (section == null) {
        return new byte[0];
      }
      long offset = (long)section.RawOffset + rva - section.VirtualAddress;
      long end = Math.Min(offset + length, (long)section.RawOffset + section.RawSize);
      byte[] bytes = new byte[Math.Max(0, end - offset)];
      Array.Copy(File, offset, bytes, 0, bytes.Length);
      return bytes;
    }

    // The index of the function whose unwind range holds rva; -1 when none does.
    int FunctionContaining(uint rva) {
      int low = 0;
      int high = FunctionStarts.Length;
      while (low < high) {
        int middle = (low + high) / 2;
        if (rva < FunctionStarts[middle]) {
          high = middle;
        } else {
          low = middle + 1;
        }
      }
      int index = low - 1;
      bool isOutsideEveryFunction = index < 0 || rva >= FunctionEnds[index];
      if (isOutsideEveryFunction) {
        return -1;
      }
      return index;
    }

    // The start of the function whose unwind range holds rva; null when none does.
    public uint? FunctionStart(uint rva) {
      int index = FunctionContaining(rva);
      if (index < 0) {
        return null;
      }
      return FunctionStarts[index];
    }

    // The end of the function whose unwind range holds rva; null when none does.
    public uint? FunctionEnd(uint rva) {
      int index = FunctionContaining(rva);
      if (index < 0) {
        return null;
      }
      return FunctionEnds[index];
    }
  }
}
