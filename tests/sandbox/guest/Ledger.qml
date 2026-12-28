import QtQuick
import Quickshell.Io

// The ledger's eye inside the shell: what every widget of the bar and every open window shows, and where. It sits in the bar as
// a module of no size. A module like it is handed a facade of the bar, so it asks a widget of Omarchy's own for the real one.
Item {
  id: root
  property var bar: null
  property string moduleName: ""
  implicitWidth: 0
  implicitHeight: 0

  function realBar() {
    if (bar && bar.moduleSlots !== undefined) return bar
    for (var up = root.parent; up; up = up.parent) {
      if (!up.pool || !up.pool.hosts) continue
      for (var key in up.pool.hosts) { var it = up.pool.hosts[key].activeItem; if (it && it.bar && it.bar.moduleSlots !== undefined) return it.bar }
    }
    return null
  }
  function each(list, f) { if (list) for (var i = 0; i < (list.length || 0); i++) if (list[i]) f(list[i]) }
  function at(item) { var p = item.mapToItem(null, 0, 0); return { x: Math.round(p.x), y: Math.round(p.y), w: Math.round(item.width), h: Math.round(item.height) } }

  // Every text, press area, indicator and failed picture that shows under an item.
  function look(item, into) {
    if (!item || item.visible === false || item.opacity < 0.02 || item.mapToItem === undefined) return
    var isText = typeof item.text === "string" && (typeof item.paintedWidth === "number" || item.cursorPosition !== undefined)
    if (isText && item.text !== "") { var t = at(item); t.t = item.text; into.texts.push(t) }
    if (!isText && item.source !== undefined && item.status !== undefined && String(item.source) !== "") { into.pictures++; if (item.status === 3) into.broken.push(String(item.source)) }
    if (item.pressedButtons !== undefined && item.containsMouse !== undefined && item.enabled && item.width > 0 && item.height > 0) { var spot = item.mapToGlobal(0, 0); if (item.acceptedButtons === undefined || item.acceptedButtons !== 0) into.areas.push({ x: Math.round(spot.x), y: Math.round(spot.y), w: Math.round(item.width), h: Math.round(item.height), wx: at(item).x, wy: at(item).y }) }
    if (item.indicatorBlock !== undefined && item.width > 0) { var n = at(item); n.id = String(item).split("_")[0]; n.active = item.effectiveActive === true; n.tip = String(item.tooltipText || ""); into.indicators.push(n) }
    if (typeof item.tooltipText === "string" && item.tooltipText !== "") into.tips.push(item.tooltipText)
    each(item.children, function(child) { look(child, into) })
  }
  function seen(items) { var into = { texts: [], areas: [], pictures: 0, tips: [], broken: [], indicators: [] }; each(items, function(item) { look(item, into) }); return into }

  // Windows are not among an item's children, so they are looked for in everything an object holds.
  function windows(thing, found, visited, depth) {
    if (!thing || typeof thing !== "object" || depth > 14 || visited.has(thing)) return
    visited.add(thing)
    if (thing.backingWindowVisible !== undefined) { if (found.indexOf(thing) === -1) found.push(thing); return }
    var more = function(inner) { windows(inner, found, visited, depth + 1) }
    each(thing.data, more); if (!thing.data) each(thing.children, more); each(thing.resources, more); each(thing.instances, more)
    if (thing.item !== undefined) more(thing.item)
  }
  function describe(win) {
    var content = win.contentItem, inside = win.loadedContent ? [win.loadedContent] : (content && content.length !== undefined && content.mapToItem === undefined ? content : [content])
    var out = seen(inside); out.window = String(win).replace(/_QML.*\(/, "("); out.w = win.width; out.h = win.height; return out
  }

  IpcHandler {
    target: "ledger"
    function see(): string {
      var out = { bar: [], windows: [] }, found = [], visited = new Set(), bar = root.realBar()
      if (!bar) return "no widget knows the real bar"
      var shell = bar.shell
      root.each(bar.moduleSlots, function(slot) {
        var it = slot.activeItem; if (!it || it === root) return
        var w = root.seen([it]), p = root.at(slot)
        root.windows(it, found, visited, 0)
        out.bar.push({ id: slot.moduleName, section: slot.region, x: p.x, y: p.y, w: p.w, h: p.h, shown: slot.visible === true && slot.width > 0 && it.visible === true, texts: w.texts, tips: w.tips, indicators: w.indicators, pictures: w.pictures, broken: w.broken })
      })
      for (var id in shell.panelLoaders) if (shell.panelLoaders[id]) root.windows(shell.panelLoaders[id].item, found, visited, 0)
      root.each(["omarchy.dock", "omarchy.notifications", "omarchy.lock", "omarchy.polkit", "omarchy.reminders"], function(name) { try { root.windows(shell.firstPartyServiceFor(name), found, visited, 0) } catch (e) { } })
      root.each(found, function(win) { if (win.visible && win.backingWindowVisible) try { out.windows.push(root.describe(win)) } catch (e) { out.windows.push({ window: String(win), error: String(e), texts: [], broken: [] }) } })
      return JSON.stringify(out)
    }
  }
}
