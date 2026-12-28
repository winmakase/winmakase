// A program that plays, and that nobody hears: its sound is silence. Windows has it in its mixer as any other.
using System; using System.IO; using System.Media; using System.Reflection; using System.Text; using System.Threading;
[assembly: AssemblyTitle("A quiet program")]
static class Quiet { static void Main() {
  const int rate = 44100, bytes = rate * 2; var m = new MemoryStream(); var w = new BinaryWriter(m);
  w.Write(Encoding.ASCII.GetBytes("RIFF")); w.Write(36 + bytes); w.Write(Encoding.ASCII.GetBytes("WAVEfmt ")); w.Write(16); w.Write((short)1); w.Write((short)1); w.Write(rate); w.Write(rate * 2); w.Write((short)2); w.Write((short)16);
  w.Write(Encoding.ASCII.GetBytes("data")); w.Write(bytes); w.Write(new byte[bytes]); m.Position = 0;
  new SoundPlayer(m).PlayLooping(); Thread.Sleep(Timeout.Infinite); } }
