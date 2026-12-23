"""foodbank: the `vanruns` request (benchmark D). See foodbank.py."""

from projects import foodbank

globals().update(foodbank.request("vanruns"))
