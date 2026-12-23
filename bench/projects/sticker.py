"""foodbank: the `sticker` request (benchmark D). See foodbank.py."""

from projects import buried, foodbank

globals().update(buried.request(foodbank, "sticker"))
