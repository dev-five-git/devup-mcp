(targets) => {
  const names = [
    "color", "backgroundColor", "fontFamily", "fontSize", "fontWeight", "lineHeight", "letterSpacing",
    "borderTopWidth", "borderRightWidth", "borderBottomWidth", "borderLeftWidth",
    "borderTopColor", "borderRightColor", "borderBottomColor", "borderLeftColor",
    "borderTopStyle", "borderRightStyle", "borderBottomStyle", "borderLeftStyle", "borderTopLeftRadius",
  ];
  return targets.map(({ nodeId, selector, state }) => {
    const found = document.querySelectorAll(selector);
    const row = { nodeId, count: found.length, ...(state ? { state } : {}) };
    if (found.length !== 1) return row;
    const rect = found[0].getBoundingClientRect();
    const computed = getComputedStyle(found[0]);
    return {
      ...row,
      box: { x: rect.x + scrollX, y: rect.y + scrollY, width: rect.width, height: rect.height },
      style: Object.fromEntries(names.map((name) => [name, computed[name]])),
    };
  });
}
