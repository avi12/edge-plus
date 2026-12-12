namespace EdgePlus.Re {
  public static class LineDiff {
    // Pairs (oldIndex, newIndex) of the longest common subsequence; -1 marks a gap.
    public static System.Collections.Generic.List<int[]> Align(string[] a, string[] b) {
      int n = a.Length, m = b.Length;
      var table = new int[n + 1, m + 1];
      for (int i = n - 1; i >= 0; i--) {
        for (int j = m - 1; j >= 0; j--) {
          table[i, j] = a[i] == b[j] ? table[i + 1, j + 1] + 1 : System.Math.Max(table[i + 1, j], table[i, j + 1]);
        }
      }
      var pairs = new System.Collections.Generic.List<int[]>();
      int x = 0, y = 0;
      while (x < n || y < m) {
        if (x < n && y < m && a[x] == b[y]) { pairs.Add(new[] { x, y }); x++; y++; }
        else if (y >= m || (x < n && table[x + 1, y] >= table[x, y + 1])) { pairs.Add(new[] { x, -1 }); x++; }
        else { pairs.Add(new[] { -1, y }); y++; }
      }
      return pairs;
    }
  }
}
