"""foodbank: the `pick` request (benchmark D). See foodbank.py."""

from projects import foodbank

globals().update(foodbank.request("pick"))
