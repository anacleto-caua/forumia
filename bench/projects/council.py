"""foodbank: the `council` request (benchmark D). See foodbank.py."""

from projects import buried, foodbank

globals().update(buried.request(foodbank, "council"))
