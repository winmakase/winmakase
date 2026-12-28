using System; using System.Drawing; using System.IO; using System.Windows.Forms;
static class Box { [STAThread] static void Main(string[] a) {
  Form f = new Form(); f.Text = "box"; f.StartPosition = FormStartPosition.Manual; f.Bounds = new Rectangle(200, 300, 600, 300);
  TextBox t = new TextBox(); t.Multiline = true; t.Dock = DockStyle.Fill; t.TextChanged += delegate { File.WriteAllText(a[0], t.Text, new System.Text.UTF8Encoding(false)); }; /* an emoji comes in two halves, and the usual encoding stops at half a one */ f.Controls.Add(t);
  f.Shown += delegate { f.Activate(); t.Focus(); if (a.Length > 1) System.Threading.EventWaitHandle.OpenExisting(a[1]).Set(); /* from here on it comes to the front by nobody but whoever asks for it */ }; Application.Run(f); } }
