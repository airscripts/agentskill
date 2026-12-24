// Runs before the page is drawn, so that a chosen theme never flashes the other one.
{
  const root = document.documentElement;

  root.classList.add("js");

  try {
    const theme = localStorage.getItem("agentskill-theme");

    if (theme === "light" || theme === "dark") {
      root.dataset.theme = theme;
    }
  } catch {
    // Without storage the page follows the system.
  }
}
