"""Run after npm run build with Playwright and Chromium headless shell."""
from playwright.sync_api import expect, sync_playwright

from built_app import SCENE, serve

# 2 channels in Local, 30 in Culture and 1 in each of 40 more categories.
SETUP = SCENE + """
localStorage.interface = '"tv"';
catalog.channels = Array.from({length: 72}, (_, i) => ({
  ...channels[1], id: 'c' + i, name: 'Channel ' + i, number: i + 1, group: i < 2 ? 'Local' : i < 32 ? 'Culture' : 'Group ' + i,
}));
"""


def press(page, *keys):
    for key in keys:
        page.keyboard.press(key)
        page.wait_for_timeout(120)


def menu(page, label):
    page.keyboard.down("Enter")
    page.wait_for_timeout(700)
    page.keyboard.up("Enter")
    page.get_by_role("menuitem", name=label).click()


with sync_playwright() as pw:
    browser = pw.chromium.launch(headless=True)
    page = browser.new_page(viewport=dict(width=960, height=540), locale="fr-FR", user_agent="Android")
    page.set_default_timeout(4000)
    page.route("**/*", serve)
    page.add_init_script(SETUP)
    page.goto("https://app.invalid/")
    card = page.locator(".tv-card:focus b")
    title = page.locator(".stage h1")
    theme = page.locator(".themes [aria-current]")

    # The list stays the default. The button beside Search turns it into rows, with the focus on the first channel.
    expect(page.locator(".channel").first).to_be_visible()
    page.get_by_role("button", name="Afficher en tuiles").focus()
    press(page, "Enter")
    expect(card).to_have_text("Channel 0")
    expect(theme).to_have_text("Local")

    # The end of a row is no way out. Down opens the next row at its top, and names the channel above.
    press(page, "ArrowRight", "ArrowRight")
    expect(card).to_have_text("Channel 1")
    expect(title).to_have_text("Channel 1")
    press(page, "ArrowDown")
    expect(theme).to_have_text("Culture")
    press(page, "ArrowDown", "ArrowDown", "ArrowDown")
    expect(theme).to_have_text("Group 34")
    gap = page.evaluate("""() => {
        const row = document.activeElement.closest('.row').getBoundingClientRect();
        return Math.abs(row.top - document.querySelector('.rows').getBoundingClientRect().top);
    }""")
    assert gap <= 2, gap
    box = theme.bounding_box()
    assert box["x"] >= 0 and box["x"] + box["width"] <= 960, box

    # Up goes a row at a time, and reaches the themes from the first row only.
    press(page, "ArrowUp")
    expect(card).to_have_text("Channel 33")
    press(page, "ArrowUp", "ArrowUp", "ArrowUp")
    expect(theme).to_have_text("Local")
    expect(card).to_have_count(1)
    press(page, "ArrowUp")
    expect(theme).to_be_focused()

    # OK on a theme goes to its row. A long one ends on "See all", whose Back returns there.
    press(page, "ArrowRight", "Enter")
    expect(card).to_have_text("Channel 2")
    expect(page.locator("[data-group='cat:culture'] .tv-card")).to_have_count(20)
    page.locator("[data-group='cat:culture'] .all").focus()
    press(page, "Enter")
    expect(page.locator(".wall .tv-card").first).to_be_focused()
    expect(page.locator(".tab[aria-current]")).to_contain_text("Culture")

    # The end of the wall does not lead to the categories beside it.
    press(page, *["ArrowDown"] * 12)
    expect(card).to_have_text("Channel 29")
    page.keyboard.press("Escape")
    expect(page.locator(".all:focus")).to_have_text("Tout voir30")

    # Back from a channel returns to the one zapped to, in the row it was opened from.
    page.locator("[data-group='cat:culture'] .tv-card").nth(3).focus()
    press(page, "Enter")
    expect(page.locator(".hud")).to_contain_text("Channel 5")
    page.keyboard.press("ArrowDown")
    expect(page.locator(".hud")).to_contain_text("Channel 6")
    page.keyboard.press("Escape")
    expect(card).to_have_text("Channel 6")
    expect(theme).to_have_text("Culture")

    # Held OK opens the channel's menu. A new favorite gets its star beside the number and a row above, and keeps the focus.
    focused = page.locator(".tv-card:focus")
    expect(focused.locator(".number")).to_have_text("7")
    expect(focused.locator(".star")).to_have_count(0)
    menu(page, "Ajouter à Favoris")
    expect(focused.locator(".star")).to_be_visible()
    expect(card).to_have_text("Channel 6")
    expect(theme).to_have_text("Culture")
    expect(page.locator(".themes")).to_contain_text("Favoris")
    expect(focused).to_be_in_viewport(ratio=1)

    # Hiding the channel under the focus leaves it in the rows.
    menu(page, "Masquer cette chaîne")
    expect(card).to_have_count(1)
    expect(card).not_to_have_text("Channel 6")

    # The choice survives a restart.
    page.reload()
    expect(page.locator(".themes")).to_be_visible()
    page.get_by_role("button", name="Afficher en liste").focus()
    press(page, "Enter")
    expect(page.locator(".channel").first).to_be_visible()
    browser.close()
    print("TV Live rows passed")
