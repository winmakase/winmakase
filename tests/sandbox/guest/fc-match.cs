// Omarchy asks fc-match which font is in use. Answers with the one the rig installed. It goes out with the kit too, so it says who made it, as every program of ours there does.
using System.Reflection;
[assembly: AssemblyCompany("Winmakase"), AssemblyProduct("Winmakase"), AssemblyTitle("Winmakase: which font is in use"), AssemblyVersion("1.0.2.0"), AssemblyFileVersion("1.0.2.0"), AssemblyInformationalVersion("1.0.2")]
static class FcMatch { static void Main() { System.Console.Write("JetBrainsMono Nerd Font"); } }
