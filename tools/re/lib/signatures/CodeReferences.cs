// The RIP-relative and call references into a set of addresses.
using System;
using System.Collections.Generic;
using System.IO;
using System.Text;
using Iced.Intel;
using Decoder = Iced.Intel.Decoder;

namespace EdgePlus.Re {

  // A RIP-relative displacement in .text and the immediate bytes that end its
  // instruction after it.
  public sealed class RipReference : IComparable<RipReference> {
    public uint DisplacementRva;
    public int Extra;

    public int CompareTo(RipReference other) {
      int byRva = DisplacementRva.CompareTo(other.DisplacementRva);
      if (byRva != 0) {
        return byRva;
      }
      return Extra.CompareTo(other.Extra);
    }
  }

  // Raw-byte scans of .text for references into a set of addresses, the way a
  // rebuild keeps them: a ModRM byte of RIP-relative form followed by its 32-bit
  // displacement, and the rel32 of a call or jmp. No decoding: a hit is a candidate
  // the caller still has to find a function around.
  public static class CodeReferences {
    const byte ModRmFormMask = 0xC7;
    const byte RipRelativeForm = 0x05;
    // The fewest bytes before a ModRM byte and the bytes kept free after it.
    const int ModRmLead = 3;
    const int RipTail = 8;
    const int DisplacementSize = 4;
    const byte CallOpcode = 0xE8;
    const byte JumpOpcode = 0xE9;
    const int CallLength = 5;
    // Bytes of immediate that may follow a RIP-relative displacement.
    static readonly int[] RipFormExtras = { 0, 1, 4 };

    static int Displacement(byte[] file, long at) {
      return BitConverter.ToInt32(file, (int)at);
    }

    // {target: references}: every place in .text where a RIP-relative displacement
    // addresses one of `targets`.
    public static Dictionary<uint, List<RipReference>> RipReferences(PeImage image, HashSet<uint> targets) {
      var found = new Dictionary<uint, List<RipReference>>();
      byte[] file = image.File;
      long textStart = image.Text.RawOffset;
      long textSize = image.Text.RawSize;
      long baseRva = image.Text.VirtualAddress;
      foreach (int extra in RipFormExtras) {
        for (long index = 0; index < textSize - ModRmLead - RipTail; index++) {
          bool isRipRelativeModRm = (file[textStart + ModRmLead + index] & ModRmFormMask) == RipRelativeForm;
          if (!isRipRelativeModRm) {
            continue;
          }
          long position = index + ModRmLead + 1;
          long destination = baseRva + position + DisplacementSize + extra + Displacement(file, textStart + position);
          bool isWanted = destination >= 0 && destination <= uint.MaxValue && targets.Contains((uint)destination);
          if (!isWanted) {
            continue;
          }
          if (!found.TryGetValue((uint)destination, out List<RipReference> list)) {
            list = new List<RipReference>();
            found[(uint)destination] = list;
          }
          list.Add(new RipReference { DisplacementRva = (uint)(baseRva + position), Extra = extra });
        }
      }
      return found;
    }

    // {target: displacement RVAs}: every `call rel32` / `jmp rel32` in .text that
    // lands on one of `targets`; the displacement is the 4 bytes after the opcode.
    public static Dictionary<uint, List<uint>> CallReferences(PeImage image, HashSet<uint> targets) {
      var found = new Dictionary<uint, List<uint>>();
      byte[] file = image.File;
      long textStart = image.Text.RawOffset;
      long textSize = image.Text.RawSize;
      long baseRva = image.Text.VirtualAddress;
      for (long index = 0; index < textSize - CallLength; index++) {
        byte opcode = file[textStart + index];
        bool isCallOrJump = opcode == CallOpcode || opcode == JumpOpcode;
        if (!isCallOrJump) {
          continue;
        }
        long position = index + 1;
        long destination = baseRva + position + DisplacementSize + Displacement(file, textStart + position);
        bool isWanted = destination >= 0 && destination <= uint.MaxValue && targets.Contains((uint)destination);
        if (!isWanted) {
          continue;
        }
        if (!found.TryGetValue((uint)destination, out List<uint> list)) {
          list = new List<uint>();
          found[(uint)destination] = list;
        }
        list.Add((uint)(baseRva + position));
      }
      return found;
    }
  }
}
